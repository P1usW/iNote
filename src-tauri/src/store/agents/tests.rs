use super::*;
use serde_json::json;
use tempfile::tempdir;

#[test]
fn scoped_folder_tracks_rename_and_never_reuses_a_deleted_grant() -> Result<()> {
    let dir = tempdir()?;
    let (mut ui, mut s) = setup(dir.path(), "edit")?;
    let profile = ui.active_profile()?.to_owned();
    for folder in ["A", "AB"] {
        s.call("create_folder", json!({"name":folder}))?;
        s.call(
            "create_document",
            json!({"folder":folder,"name":"x.md","value":"hello"}),
        )?;
        s.call(
            "create_document",
            json!({"folder":folder,"name":"y.mmd","value":"hello"}),
        )?;
    }
    let tree = ui.run(Some(&profile), Request::List, None)?;
    let uid = tree
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "A")
        .unwrap()["uid"]
        .as_str()
        .unwrap();
    ui.manage_agents(json!({"type":"change","id":s.id,"name":"Agent","policy":{"sections":{},"folders":{(uid):{"mode":"edit","delete":true,"formats":[".md"]}}}}))?;
    let hits = s.call("search", json!({"query":"hello"}))?;
    assert_eq!(hits["items"].as_array().unwrap().len(), 1);
    let version = &hits["version"];
    assert!(s
        .call("read_document", json!({"folder":"AB","name":"x.md"}))
        .is_err());
    assert!(s
        .call("read_document", json!({"folder":"A","name":"y.mmd"}))
        .is_err());
    assert!(s
        .call(
            "move_document",
            json!({"folder":"A","name":"x.md","destination":"AB","to":"out.md","version":version})
        )
        .is_err());
    assert!(s
        .call("create_document", json!({"folder":"A/../AB","name":"x.md"}))
        .is_err());
    ui.run(
        Some(&profile),
        Request::RenameFolder {
            name: "A".into(),
            to: "B".into(),
        },
        None,
    )?;
    s.call("read_document", json!({"folder":"B","name":"x.md"}))?;
    ui.run(
        Some(&profile),
        Request::DeleteFolder { name: "B".into() },
        None,
    )?;
    ui.run(
        Some(&profile),
        Request::CreateFolder {
            parent: None,
            name: "B".into(),
        },
        None,
    )?;
    assert!(s
        .call("create_document", json!({"folder":"B","name":"reused.md"}))
        .is_err());
    Ok(())
}

#[test]
fn all_personal_kinds_and_filtered_aggregates() -> Result<()> {
    let dir = tempdir()?;
    let (ui, mut s) = setup(dir.path(), "edit")?;
    let mut ids: BTreeMap<&str, Value> = BTreeMap::new();
    for &(kind, parent) in records::TABLES {
        if matches!(
            kind,
            "world_clocks"
                | "tournaments"
                | "widget_preferences"
                | "recorder_preferences"
                | "recordings"
                | "finance_accounts"
                | "finance_budgets"
                | "finance_schedules"
                | "diary_photos"
                | "diary_preferences"
                | "tracking_preferences"
                | "calendar_rules"
        ) {
            assert!(s.call("describe_format", json!({"kind":kind})).is_err());
            continue;
        }
        let mut value = s.call("describe_format", json!({"kind":kind}))?["defaults"].clone();
        for field in ["name", "front", "back", "from", "to", "body"] {
            if value.get(field).is_some() {
                value[field] = json!("example");
            }
        }
        if let Some(key) = parent {
            value["parent"] = ids[key].clone();
        }
        match kind {
            "diary_entries" => value["id"] = json!("2026-03-15"),
            "finance_transactions" => {
                value["cents"] = json!(100);
                value["date"] = json!("2026-03-15");
            }
            "contacts" => value["birthday"] = json!("1999-03-15"),
            _ => {}
        }
        let info = s.call("describe_format", json!({"kind":kind}))?;
        let output = if info["id"] == "settings" || info["id"] == "prefs" {
            s.call(
                "update_record",
                json!({"kind":kind,"id":info["id"],"value":value,"version":info["version"]}),
            )?
        } else {
            s.call("create_record", json!({"kind":kind,"value":value}))?
        };
        ids.insert(kind, output["id"].clone());
        let items = s.call("list_records", json!({"kind":kind}))?;
        assert_eq!(items["items"][0]["id"], output["id"]);
    }
    let profile = s.call("read_profile", json!({}))?;
    assert_eq!(profile["login"], "User");
    s.call("update_profile", json!({"value":{"toolOrder":profile["toolOrder"],"favoriteTools":["diary"]},"version":profile["version"]}))?;
    let updated = s.call("read_profile", json!({}))?;
    assert_eq!(updated["favoriteTools"], json!(["diary"]));
    assert!(s
        .call("delete_avatar", json!({"version":updated["version"]}))
        .is_err());

    let forbidden = json!({"name":"token","parent":ids["http_environments"],"secret":true,"value":"must-not-persist"});
    assert!(s
        .call(
            "create_record",
            json!({"kind":"http_variables","value":forbidden})
        )
        .is_err());
    s.call("create_calendar_event",json!({"value":{"title":"Hi","description":"","start":"2026-03-15T10:00","end":"2026-03-15T10:30","allDay":false,"color":"#fefefe"}}))?;
    let dates = json!({"start":"2026-03-15T00:00","end":"2026-03-16T00:00"});
    assert_eq!(
        s.call("list_calendar_events", dates.clone())?["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    ui.manage_agents(json!({"type":"change","id":s.id,"name":"Test","policy":{"folders":{},"sections":{"calendar":grant("read"),"today":grant("read")}}}))?;
    assert_eq!(
        s.call("list_calendar_events", dates)?["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let summary = s.call(
        "today_summary",
        json!({"date":"2026-03-15","startMs":0,"endMs":20}),
    )?;
    assert!(summary.get("income").is_none() && summary.get("contacts").is_none());
    assert!(s.call("list_records", json!({"kind":"contacts"})).is_err());
    assert!(s.call("read_profile", json!({})).is_err());
    ui.manage_agents(json!({"type":"rotate","id":s.id,"automatic":false}))?;
    assert!(s.heartbeat().is_err());
    Ok(())
}

#[test]
fn two_clients_and_a_stale_diary_draft() -> Result<()> {
    let dir = tempdir()?;
    let (mut ui, mut a) = setup(dir.path(), "edit")?;
    let (_, mut b) = setup(dir.path(), "edit")?;
    let p = ui.active_profile()?.to_owned();
    let row = json!({"id":"2026-04-04","title":"","mood":0,"body":"base"});
    a.call("create_record", json!({"kind":"diary_entries","value":row}))?;
    let mut edit = json!({"kind":"diary_entries","id":row["id"],"value":{"body":"changed"}});
    let first = a.call("list_records", json!({"kind":"diary_entries"}))?;
    let second = b.call("list_records", json!({"kind":"diary_entries"}))?;
    edit["version"] = first["version"].clone();
    a.call("update_record", edit.clone())?;
    edit["version"] = second["version"].clone();
    assert!(b.call("update_record", edit).is_err());
    let stale = Request::CompareRecord {
        kind: "diary_entries".into(),
        id: "2026-04-04".into(),
        previous: row.clone(),
        row: row.clone(),
    };
    assert!(ui.run(Some(&p), stale, None).is_err());
    assert_eq!(ui.list_records("diary_entries")?[0]["body"], "changed");
    ui.manage_agents(json!({"type":"enable","enabled":false}))?;
    assert!(a.tools().is_err() && b.tools().is_err());
    Ok(())
}

#[test]
fn permission_boundary_for_mixed_folder_and_nested_content() -> Result<()> {
    let dir = tempdir()?;
    let (ui, mut s) = setup(dir.path(), "edit")?;
    s.call("create_folder", json!({"name":"A"}))?;
    s.call("create_folder", json!({"name":"B","folder":"A"}))?;
    s.call("create_document", json!({"folder":"A/B","name":"x.md"}))?;
    let list = s.call("list_workspace", json!({}))?;
    let uid = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "A/B")
        .unwrap()["uid"]
        .as_str()
        .unwrap();
    let mut root = grant("edit");
    root["delete"] = json!(true);
    ui.manage_agents(json!({"type":"change","id":s.id,"name":"A","policy":{"sections":{},"folders":{"*":root,(uid):grant("read")}}}))?;
    assert!(s
        .call(
            "delete_folder",
            json!({"folder":"A","version":list["version"]})
        )
        .is_err());
    assert!(s
        .call(
            "move_folder",
            json!({"folder":"A","to":"C","destination":"","version":list["version"]})
        )
        .is_err());
    assert!(s
        .call("create_document", json!({"folder":"A/B","name":"test.md"}))
        .is_err());
    s.call("read_document", json!({"folder":"A/B","name":"x.md"}))?;

    ui.manage_agents(json!({"type":"change","id":s.id,"name":"A","policy":{"sections":{},"folders":{"*":root,(uid):grant("edit")}}}))?;
    assert!(s.call("move_document", json!({"folder":"A/B","name":"x.md","destination":"A","to":"x.md","version":list["version"]})).is_err());
    let saved = s.call("read_document", json!({"folder":"A/B","name":"x.md"}))?;
    s.call(
        "update_document",
        json!({"folder":"A/B","name":"x.md","version":saved["version"],"value":"ok"}),
    )?;
    Ok(())
}

fn grant(mode: &str) -> Value {
    json!({"mode":mode,"delete":false,"formats":[".md",".todo.json",".mmd",".inote.json",".table.json",".mind.json",".gantt.json",".canvas.json",".slides.json",".erd.json",".notebook.json"]})
}

fn setup(path: &Path, mode: &str) -> Result<(Store, Session)> {
    let mut store = Store::open(path.to_owned())?;
    store.run(
        None,
        Request::Login {
            login: "User".into(),
        },
        None,
    )?;
    store.manage_agents(json!({"type":"enable","enabled":true}))?;
    let sections = [
        "profile",
        "diary",
        "calendar",
        "finance",
        "typing",
        "timeTracking",
        "contacts",
        "timer",
        "today",
        "library",
        "cards",
        "http",
    ]
    .into_iter()
    .map(|s| (s, grant(mode)))
    .collect::<BTreeMap<_, _>>();
    let result=store.manage_agents(json!({"type":"create","name":"Codex","client":"other","automatic":false,"policy":{"sections":sections,"folders":{"*":grant(mode)}}}))?;
    let id = result["id"].as_str().unwrap().to_string();
    let client: Value = serde_json::from_str(result["snippet"].as_str().unwrap())?;
    let token = client["mcpServers"][format!("inote-{id}")]["env"]["INOTE_MCP_TOKEN"]
        .as_str()
        .unwrap();
    assert!(!store
        .agent_status(store.active_profile()?)?
        .to_string()
        .contains(token));
    let session = Session::connect(path.to_owned(), id, token)?;
    Ok((store, session))
}

#[test]
fn permissions_and_revocation_apply_to_live_sessions() -> Result<()> {
    let dir = tempdir()?;
    let (mut ui, mut s) = setup(dir.path(), "add")?;
    let p = ui.active_profile()?.to_owned();
    assert!(s.call("list_workspace", json!({})).is_err());
    s.call("create_folder", json!({"name":"A"}))?;
    let new = json!({"folder":"A","name":"x.md","value":"hello"});
    s.call("create_document", new.clone())?;
    assert!(s.call("create_document", new).is_err());
    assert!(s
        .call("read_document", json!({"folder":"A","name":"x.md"}))
        .is_err());
    let diary = json!({"kind":"diary_entries","value":{"id":"2026-01-01","body":"private"}});
    s.call("create_record", diary.clone())?;
    assert!(s.call("create_record", diary).is_err());
    assert!(s
        .call("list_records", json!({"kind":"diary_entries"}))
        .is_err());
    assert!(s
        .call(
            "create_record",
            json!({"kind":"timer_preferences","value":{}})
        )
        .is_err());
    ui.manage_agents(json!({"type":"change","id":s.id,"name":"Other","policy":{"sections":{},"folders":{"*":grant("read")}}}))?;
    assert_eq!(
        s.call("read_document", json!({"folder":"A","name":"x.md"}))?["value"],
        "hello"
    );
    assert!(s.call("create_folder", json!({"name":"B"})).is_err());
    ui.run(Some(&p), Request::Logout, None)?;
    ui.run(
        None,
        Request::Login {
            login: "Second".into(),
        },
        None,
    )?;
    assert!(ui
        .manage_agents(json!({"type":"toggle","id":s.id,"enabled":false}))
        .is_err());
    assert_eq!(
        s.call("read_document", json!({"folder":"A","name":"x.md"}))?["value"],
        "hello"
    );
    let other = ui.active_profile()?.to_string();
    ui.run(Some(&other), Request::Logout, None)?;
    ui.run(None, Request::DeleteProfile { id: p }, None)?;
    assert!(s.tools().is_err());
    Ok(())
}

#[test]
fn editing_a_graph_preserves_hidden_references() -> Result<()> {
    let dir = tempdir()?;
    let (ui, mut s) = setup(dir.path(), "edit")?;
    s.call("create_folder", json!({"name":"A"}))?;
    let uid = s.call("create_document", json!({"folder":"A","name":"hidden.md"}))?["uid"].clone();
    let mut value = workspace::example(".inote.json")?;
    value["nodes"][0]["link"] = uid.clone();
    s.call(
        "create_document",
        json!({"folder":"A","name":"graph.inote.json","value":value}),
    )?;
    ui.manage_agents(json!({"type":"change","id":s.id,"name":"Graph","policy":{"sections":{},"folders":{"*":{"mode":"edit","formats":[".inote.json"]}}}}))?;

    let target = json!({"folder":"A","name":"graph.inote.json"});
    let read = s.call("read_document", target.clone())?;
    assert_eq!(read["value"]["nodes"][0]["link"], "missing");
    assert!(!read.to_string().contains(uid.as_str().unwrap()));
    assert_eq!(s.call("search", json!({"query":uid}))?["items"], json!([]));
    let mut edit = target.clone();
    edit["version"] = read["version"].clone();
    edit["patch"] = json!([{"op":"replace","path":"/nodes/0/link","value":uid}]);
    assert!(s.call("patch_document", edit.clone()).is_err());
    edit["patch"] = json!([{"op":"replace","path":"/nodes/0/label","value":"New label"}]);
    s.call("patch_document", edit)?;
    let raw = ui.read_draft("A", "graph.inote.json")?;
    let saved: Value = serde_json::from_str(raw["content"].as_str().unwrap())?;
    assert_eq!(saved["nodes"][0]["label"], "New label");
    assert_eq!(saved["nodes"][0]["link"], uid);
    Ok(())
}

#[test]
fn pdf_annotations_require_a_grant_and_preserve_the_original() -> Result<()> {
    let dir = tempdir()?;
    let (mut ui, mut s) = setup(dir.path(), "edit")?;
    s.call("create_folder", json!({"name":"A"}))?;
    let name = "Study.pdf.json";
    let target = json!({"folder":"A","name":name});
    let mut original = workspace::example(files::PDF)?;
    original["data"] = json!(base64::Engine::encode(
        &base64::prelude::BASE64_STANDARD,
        b"%PDF-1.5\n%%EOF"
    ));
    ui.create_with_content("A", name, &original.to_string())?;
    assert!(s.call("read_document", target.clone()).is_err());
    assert_eq!(
        s.call("search", json!({"query":"Example"}))?["items"],
        json!([])
    );

    ui.manage_agents(json!({"type":"change","id":s.id,"name":"Reader","policy":{"sections":{},"folders":{"*":{"mode":"edit","formats":[files::PDF]}}}}))?;
    assert!(s
        .call(
            "create_document",
            json!({"folder":"A","name":"Blank.pdf.json"})
        )
        .is_err());
    let info = s.call("describe_format", json!({"kind":files::PDF}))?;
    let read = s.call("read_document", target)?;
    assert_eq!(read["value"], info["example"]);
    assert!(read["value"].get("data").is_none());
    assert_eq!(
        s.call("search", json!({"query":"Example"}))?["items"][0]["name"],
        name
    );
    let mut patch = json!({"folder":"A","name":name,"version":read["version"],"patch":[{"op":"replace","path":"/pages/0/text","value":"New"}]});
    assert!(s.call("patch_document", patch.clone()).is_err());
    patch["patch"][0]["path"] = json!("/marks/0/comment");
    s.call("patch_document", patch)?;
    original["marks"][0]["comment"] = json!("New");
    let saved = ui.read_draft("A", name)?;
    assert_eq!(
        serde_json::from_str::<Value>(saved["content"].as_str().unwrap())?,
        original
    );
    Ok(())
}

#[test]
fn documents_and_conflicts() -> Result<()> {
    let dir = tempdir()?;
    let (mut ui, mut s) = setup(dir.path(), "edit")?;
    s.call("create_folder", json!({"name":"Notes"}))?;
    for ext in grant("edit")["formats"].as_array().unwrap() {
        let name = format!("file{}", ext.as_str().unwrap());
        let template = s.call("describe_format", json!({"kind":ext}))?;
        let body = template["example"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| template["example"].to_string());
        files::validate_content(&name, &body)?;
        let target = json!({"folder":"Notes","name":name});
        s.call("create_document", target.clone())?;
        let read = s.call("read_document", target.clone())?;
        s.call(
            "update_document",
            json!({"folder":"Notes","name":name,"value":read["value"],"version":read["version"]}),
        )?;
        let current = s.access()?.revision;
        assert!(s
            .call(
                "delete_document",
                json!({"folder":"Notes","name":name,"version":current})
            )
            .is_err());
    }
    let version = s.access()?.revision;
    s.call("edit_task",json!({"folder":"Notes","name":"file.todo.json","version":version,"value":{"title":"First"}}))?;
    let current = s.access()?.revision;
    assert!(s
        .call(
            "edit_task",
            json!({"folder":"Notes","name":"file.todo.json","version":current,"value":"invalid"})
        )
        .is_err());
    let old = ui.read_draft("Notes", "file.md")?;
    let v = s.access()?.revision;
    let update = json!({"folder":"Notes","name":"file.md","version":v,"value":"new"});
    s.call("update_document", update.clone())?;
    assert!(s.call("update_document", update).is_err());
    let p = ui.active_profile()?.to_owned();
    assert!(ui
        .run(
            Some(&p),
            Request::SaveDraft {
                folder: "Notes".into(),
                name: "file.md".into(),
                version: old["version"].as_str().unwrap().into(),
                content: "stale".into()
            },
            None
        )
        .is_err());
    assert_eq!(ui.read_draft("Notes", "file.md")?["content"], "new");
    Ok(())
}

#[test]
fn configuration_preserves_other_servers_and_rejects_replacement() -> Result<()> {
    let dir = tempdir()?;
    for client in ["codex", "claudeCode", "claudeDesktop"] {
        let file = dir.path().join(client);
        let source = if client == "codex" {
            "# retained\n[mcp_servers.other]\ncommand='else'"
        } else {
            r#"{"mcpServers":{"other":{"command":"else"}},"ui":1}"#
        };
        fs::write(&file, source)?;
        let item = config::entry("example", "secret")?;
        if client == "codex" {
            let block = config::merge(client, "", "example", None, Some(&item))?;
            format!("[mcp_servers]\n{source}\n{block}").parse::<toml_edit::DocumentMut>()?;
        }
        config::install(&file, client, "example", None, Some(&item))?;
        assert!(config::install(&file, client, "example", None, Some(&item)).is_err());
        assert!(config::install(&file, client, "example", Some("wrong"), None).is_err());
        config::install(&file, client, "example", Some(&hash("secret")), None)?;
        let after = fs::read_to_string(file)?;
        assert!(after.contains("else") && !after.contains("secret"));
    }
    Ok(())
}

#[test]
fn private_drafts_only_expose_status_to_the_originating_connection() -> Result<()> {
    let dir = tempdir()?;
    let (ui, mut s) = setup(dir.path(), "add")?;
    let request = s.call(
        "create_record",
        json!({
            "kind":"diary_entries","value":{"id":"2027-01-01","body":"private"},
            "taskTitle":"Draft","draft":true
        }),
    )?;
    let id = &request["proposalId"];
    assert_eq!(request["success"], false);
    assert_eq!(
        s.call("proposal_status", json!({"id":id}))?,
        json!({"status":"draft"})
    );
    assert!(s
        .call("list_records", json!({"kind":"diary_entries"}))
        .is_err());
    assert_eq!(ui.list_records("diary_entries")?, json!([]));

    let (_, mut other) = setup(dir.path(), "edit")?;
    assert!(other.call("proposal_status", json!({"id":id})).is_err());
    let preview = ui.inspect_action(id.as_str().unwrap())?;
    assert_eq!(preview["after"]["body"], "private");
    ui.manage_agents(json!({"type":"decide","id":id,"approve":true,"token":preview["token"]}))?;
    assert_eq!(
        s.call("proposal_status", json!({"id":id}))?,
        json!({"status":"approved"})
    );
    assert!(s
        .call("list_records", json!({"kind":"diary_entries"}))
        .is_err());
    assert_eq!(ui.list_records("diary_entries")?[0]["body"], "private");
    Ok(())
}

#[test]
fn session_undo_only_removes_folders_emptied_by_selected_changes() -> Result<()> {
    let dir = tempdir()?;
    let (ui, mut s) = setup(dir.path(), "edit")?;
    s.call("create_folder", json!({"name":"A"}))?;
    s.call(
        "create_document",
        json!({"folder":"A","name":"memo.md","value":"one"}),
    )?;
    let version = s.access()?.revision;
    s.call(
        "update_document",
        json!({"folder":"A","name":"memo.md","value":"two","version":version}),
    )?;
    let actions = ui.action_list()?;
    let ids = actions
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].clone())
        .collect::<Vec<_>>();
    let path = ui.directory.join(ui.active_profile()?).join("A");
    let preview = ui.manage_agents(json!({"type":"undo","ids":ids}))?;
    let request = json!({"type":"undo","ids":ids,"token":preview["token"]});
    fs::write(path.join("manual.md"), "keep")?;
    assert!(ui.manage_agents(request.clone()).is_err());
    assert_eq!(fs::read_to_string(path.join("memo.md"))?, "two");
    fs::remove_file(path.join("manual.md"))?;
    ui.manage_agents(request)?;
    assert!(!path.exists());
    Ok(())
}

#[test]
fn undo_follows_publication_order_and_rechecks_later_edits() -> Result<()> {
    let dir = tempdir()?;
    let (ui, mut s) = setup(dir.path(), "edit")?;
    s.call("create_folder", json!({"name":"A"}))?;
    let raw = r#"{"data":"plain Markdown"}"#;
    s.call(
        "create_document",
        json!({"folder":"A","name":"memo.md","value":raw}),
    )?;
    let version = s.access()?.revision;
    let mut ids = Vec::new();
    for value in ["first", "second"] {
        let draft = s.call(
            "update_document",
            json!({"folder":"A","name":"memo.md","draft":true,"version":version,"value":value}),
        )?;
        ids.push(draft["proposalId"].clone());
    }

    for id in ids.iter().rev() {
        let preview = ui.manage_agents(json!({"type":"review","id":id}))?;
        ui.manage_agents(json!({"type":"decide","id":id,"approve":true,"token":preview["token"]}))?;
    }
    let undo = ui.manage_agents(json!({"type":"undo","ids":ids}))?;
    assert_eq!(undo["changes"][0]["before"], "first");
    assert_eq!(undo["changes"][1]["after"], raw);
    let path = ui.directory.join(ui.active_profile()?).join("A/memo.md");
    fs::write(&path, "manual")?;
    assert!(ui
        .manage_agents(json!({"type":"undo","ids":ids,"token":undo["token"]}))
        .is_err());
    assert_eq!(fs::read_to_string(&path)?, "manual");
    fs::write(&path, "first")?;
    ui.manage_agents(json!({"type":"undo","ids":ids,"token":undo["token"]}))?;
    assert_eq!(fs::read_to_string(path)?, raw);
    Ok(())
}

#[test]
fn proposals_recheck_current_access_and_versions_before_publish_and_undo() -> Result<()> {
    let dir = tempdir()?;
    let (ui, mut s) = setup(dir.path(), "edit")?;
    s.call("create_folder", json!({"name":"A"}))?;
    let args = json!({"folder":"A","name":"memo.md"});
    s.call(
        "create_document",
        json!({"folder":"A","name":"memo.md","value":"before"}),
    )?;
    ui.manage_agents(json!({"type":"change","id":s.id,"name":"Editor","policy":{"sections":{},"approvals":["update_document"],"folders":{"*":{"mode":"edit","delete":true,"formats":[".md"]}}}}))?;
    let mut edit = json!({"folder":"A","name":"memo.md","value":"proposal","version":s.call("read_document",args.clone())?["version"]});
    let request = s.call("update_document", edit.clone())?;
    assert_eq!(request["status"], "pending");
    let id = &request["proposalId"];
    assert_eq!(s.call("read_document", args.clone())?["value"], "before");
    let review = ui.manage_agents(json!({"type":"review","id":id}))?;
    fs::write(
        ui.directory.join(ui.active_profile()?).join("A/memo.md"),
        "manual",
    )?;
    assert!(ui
        .manage_agents(json!({"type":"decide","id":id,"approve":true,"token":review["token"]}))
        .is_err());
    let latest = ui.manage_agents(json!({"type":"review","id":id}))?;
    assert_eq!(latest["changed"], true);
    ui.manage_agents(json!({"type":"decide","id":id,"approve":true,"token":latest["token"]}))?;
    assert_eq!(s.call("read_document", args.clone())?["value"], "proposal");
    let undo = ui.manage_agents(json!({"type":"undo","ids":[id]}))?;
    ui.manage_agents(json!({"type":"undo","ids":[id],"token":undo["token"]}))?;
    assert_eq!(s.call("read_document", args.clone())?["value"], "manual");
    edit["draft"] = json!(true);
    edit["version"] = s.call("read_document", args.clone())?["version"].clone();
    assert_eq!(s.call("update_document", edit)?["status"], "draft");
    ui.manage_agents(json!({"type":"change","id":s.id,"name":"Editor","policy":{"sections":{},"folders":{"*":{"mode":"edit","expires":1,"formats":[".md"]}}}}))?;
    assert!(s.call("read_document", args).is_err());
    Ok(())
}
