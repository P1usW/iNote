use super::*;
use anyhow::{ensure, Result};
use futures_util::StreamExt;
use std::collections::HashMap;
use zbus::{
    zvariant::{OwnedObjectPath, OwnedValue, Value as Variant},
    Connection, Proxy,
};

const DESKTOP: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const INTERFACE: &str = "org.freedesktop.portal.GlobalShortcuts";
type Fields = HashMap<String, OwnedValue>;

#[derive(Default)]
pub(super) struct Portal(tokio::sync::Mutex<Option<tauri::async_runtime::JoinHandle<()>>>);

pub(super) fn wayland() -> bool {
    std::env::var("XDG_SESSION_TYPE").is_ok_and(|s| s == "wayland")
        || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

async fn response(
    proxy: &Proxy<'_>,
    method: &str,
    token: &str,
    body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> Result<Fields> {
    let bus = proxy.connection();
    let sender = bus
        .unique_name()
        .unwrap()
        .as_str()
        .trim_start_matches(':')
        .replace('.', "_");
    let path = format!("{PATH}/request/{sender}/{token}");
    let request = Proxy::new(
        bus,
        DESKTOP,
        path.as_str(),
        "org.freedesktop.portal.Request",
    )
    .await?;
    let mut replies = request.receive_signal("Response").await?;
    let handle: OwnedObjectPath = proxy.call(method, body).await?;
    ensure!(handle.as_str() == path);
    let msg = replies
        .next()
        .await
        .ok_or_else(|| anyhow::anyhow!("portal closed"))?;
    let (status, result): (u32, Fields) = msg.body().deserialize()?;
    ensure!(status == 0);
    Ok(result)
}

pub(super) async fn bind(app: AppHandle, key: String) -> Result<()> {
    let state = app.state::<Portal>();
    let mut task = state.0.lock().await;
    if key.is_empty() {
        if let Some(old) = task.take() {
            old.abort();
        }
        return Ok(());
    }

    let bus = Connection::session().await?;
    let proxy = Proxy::new(&bus, DESKTOP, PATH, INTERFACE).await?;
    let options = HashMap::from([
        ("handle_token", Variant::from("create")),
        ("session_handle_token", Variant::from("inote")),
    ]);
    let mut result = response(&proxy, "CreateSession", "create", &(options,)).await?;
    let session = OwnedObjectPath::try_from(String::try_from(
        result
            .remove("session_handle")
            .ok_or_else(|| anyhow::anyhow!("missing session"))?,
    )?)?;
    let trigger = key
        .replace("CommandOrControl", "CTRL")
        .replace("Control", "CTRL")
        .replace("Shift", "SHIFT")
        .replace("Alt", "ALT")
        .replace("Super", "LOGO")
        .replace("Digit", "")
        .replace("Key", "");
    let shortcuts = vec![(
        "quick",
        HashMap::from([
            ("description", Variant::from("iNote")),
            ("preferred_trigger", Variant::from(trigger.as_str())),
        ]),
    )];
    let options = HashMap::from([("handle_token", Variant::from("bind"))]);
    let result = response(
        &proxy,
        "BindShortcuts",
        "bind",
        &(&session, shortcuts, "", options),
    )
    .await?;
    let shortcuts = result
        .get("shortcuts")
        .ok_or_else(|| anyhow::anyhow!("no shortcuts"))?;
    let Variant::Array(list) = &**shortcuts else {
        anyhow::bail!("no shortcuts")
    };
    ensure!(!list.is_empty());
    let mut events = proxy.receive_signal("Activated").await?;
    if let Some(old) = task.take() {
        old.abort();
    }
    let app = app.clone();
    *task = Some(tauri::async_runtime::spawn(async move {
        let _keep_alive = bus;
        while let Some(msg) = events.next().await {
            if let Ok((id, name, _, _)) = msg
                .body()
                .deserialize::<(OwnedObjectPath, String, u64, Fields)>()
            {
                if id == session && name == "quick" {
                    let _ = app.emit_to("main", "quick-request", ());
                }
            }
        }
    }));
    Ok(())
}
