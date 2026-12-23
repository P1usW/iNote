//! Run the production stdio loop in a child with a temporary profile on every OS.
//! Only the test executable can override the application data directory.
use anyhow::{ensure, Result};
use inote_core::store::{Request, Store};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--connection") {
        return inote_mcp::run(std::env::var_os("INOTE_TEST_ROOT").unwrap().into());
    }

    let root = tempfile::tempdir()?;
    let mut ui = Store::open(root.path().to_owned())?;
    ui.run(
        None,
        Request::Login {
            login: "Test".into(),
        },
        None,
    )?;
    let p = ui.active_profile()?.to_string();
    let manage =
        |store: &mut Store, action: Value| store.run(Some(&p), Request::Agents { action }, None);
    let policy = |mode: &str| json!({"sections":{"calendar":{"mode":mode}},"folders":{"*":{"mode":mode,"formats":[".md"]}}});
    manage(&mut ui, json!({"type":"enable","enabled":true}))?;
    let config = manage(
        &mut ui,
        json!({
            "type":"create","client":"other","automatic":false,"name":"Test","policy":policy("add")
        }),
    )?;
    ui.run(Some(&p), Request::Logout, None)?;
    drop(ui);

    let id = config["id"].as_str().unwrap();
    let snippet: Value = serde_json::from_str(config["snippet"].as_str().unwrap())?;
    let entry = &snippet["mcpServers"][format!("inote-{id}")];
    let mut child = Command::new(std::env::current_exe()?)
        .args(
            entry["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|arg| arg.as_str().unwrap()),
        )
        .env("INOTE_TEST_ROOT", root.path())
        .env(
            "INOTE_MCP_TOKEN",
            entry["env"]["INOTE_MCP_TOKEN"].as_str().unwrap(),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines() {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut call = |id: u32, method: &str, params: Value| -> Result<Value> {
        let mut msg = json!({"jsonrpc":"2.0","method":method,"params":params});
        if id != 0 {
            msg["id"] = json!(id);
        }
        writeln!(input, "{msg}")?;
        input.flush()?;
        if id == 0 {
            return Ok(Value::Null);
        }

        loop {
            let line = rx.recv_timeout(Duration::from_secs(8))??;
            let reply: Value = serde_json::from_str(&line)?;
            if reply["method"] == "notifications/tools/list_changed" {
                continue;
            }
            ensure!(reply["id"] == id && reply.get("error").is_none(), "{line}");
            return Ok(reply["result"].clone());
        }
    };

    call(
        1,
        "initialize",
        json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}),
    )?;
    call(0, "notifications/initialized", json!({}))?;
    let tools = call(2, "tools/list", json!({}))?;
    assert!(tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["name"] == "create_folder"));
    assert!(!tools.to_string().contains("list_workspace"));
    let create = json!({"name":"create_folder","arguments":{"name":"Work"}});
    let list = json!({"name":"list_workspace","arguments":{}});
    assert_eq!(
        call(3, "tools/call", create)?["structuredContent"]["success"],
        true
    );
    assert_eq!(call(4, "tools/call", list.clone())?["isError"], true);
    let note = json!({"name":"create_document","arguments":{"folder":"Work","name":"Note.md","value":"hello"}});
    let event = json!({"name":"create_calendar_event","arguments":{"value":{
        "title":"Meet","description":"","start":"2026-03-15T10:00","end":"2026-03-15T10:30","allDay":false,"color":"#fefefe"
    }}});
    for (n, tool) in [(5, note), (6, event)] {
        assert_eq!(
            call(n, "tools/call", tool)?["structuredContent"]["success"],
            true
        );
    }

    let mut ui = Store::open(root.path().to_owned())?;
    assert!(ui.active_profile().is_err());
    ui.run(
        None,
        Request::Login {
            login: "Test".into(),
        },
        None,
    )?;
    let content = ui.run(
        Some(&p),
        Request::Read {
            folder: "Work".into(),
            name: "Note.md".into(),
        },
        None,
    )?;
    assert_eq!(content, "hello");
    let events = ui.run(
        Some(&p),
        Request::ListCalendarEvents {
            start: "2026-03-15T00:00".into(),
            end: "2026-03-16T00:00".into(),
        },
        None,
    )?;
    assert_eq!(events[0]["title"], "Meet");
    manage(
        &mut ui,
        json!({"type":"change","id":id,"name":"Test","policy":policy("read")}),
    )?;
    assert_eq!(
        call(7, "tools/call", list)?["structuredContent"]["items"][0]["path"],
        "Work"
    );
    manage(&mut ui, json!({"type":"revoke","id":id,"cleanup":false}))?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(status.success(), "Server failed on revocation");
            break;
        }
        if start.elapsed() > Duration::from_secs(8) {
            child.kill()?;
            child.wait()?;
            anyhow::bail!("Server did not stop after revocation");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("MCP stdio process, reopening the app, changing rights and revocation passed");
    Ok(())
}
