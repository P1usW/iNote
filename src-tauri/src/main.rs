#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod archive;
mod board;
mod files;
mod store;
mod window_state;

use serde_json::Value;
use std::sync::{Arc, Mutex};
use store::{Request, Store};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

type Shared = Arc<Mutex<Store>>;

#[tauri::command]
async fn workspace(
    app: tauri::AppHandle,
    state: State<'_, Shared>,
    profile: Option<String>,
    request: Request,
) -> Result<Value, String> {
    let store = state.inner().clone();

    tauri::async_runtime::spawn_blocking(move || -> anyhow::Result<Value> {
        // Pick paths natively. The webview never supplies a filesystem destination.
        let archive_path = match &request {
            Request::ExportFolder { .. } => {
                let downloads = app.path().download_dir()?;
                std::fs::create_dir_all(&downloads)?;
                Some(downloads)
            }
            Request::ExportZip | Request::ImportZip => {
                let dialog = app.dialog().file().add_filter("ZIP", &["zip"]);
                let picked = if matches!(request, Request::ExportZip) {
                    dialog.set_file_name("iNote.zip").blocking_save_file()
                } else {
                    dialog.blocking_pick_file()
                };

                match picked {
                    Some(path) => Some(path.into_path()?),
                    None => return Ok(Value::Null),
                }
            }
            _ => None,
        };

        let mut locked = store.lock().map_err(|_| anyhow::anyhow!("storage"))?;
        locked.run(profile.as_deref(), request, archive_path.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

fn main() -> anyhow::Result<()> {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![workspace])
        .build(tauri::generate_context!())?;

    let directory = app.path().app_local_data_dir()?;
    let window_path = directory.join("window.json");
    app.manage(Arc::new(Mutex::new(Store::open(directory)?)));

    app.run(window_state::track(window_path));
    Ok(())
}
