#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod autostart;
mod desktop_widget;
mod http;
mod studio;
mod sync;
use inote_core::{files, store};
mod system_windows;
mod window_state;

use serde_json::Value;
use std::sync::{Arc, Mutex};
use store::{Request, Store};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

type Shared = Arc<Mutex<Store>>;

// The notification plugin reports Granted unconditionally on desktop.
#[tauri::command]
fn notifications_enabled(_app: tauri::AppHandle) -> bool {
    #[cfg(windows)]
    {
        use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};
        let id = windows::core::HSTRING::from(&_app.config().identifier);
        ToastNotificationManager::CreateToastNotifierWithId(&id)
            .and_then(|notifier| notifier.Setting())
            .is_ok_and(|setting| setting == NotificationSetting::Enabled)
    }
    #[cfg(not(windows))]
    {
        true
    }
}

#[tauri::command]
async fn workspace(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    state: State<'_, Shared>,
    profile: Option<String>,
    request: Request,
) -> Result<Value, String> {
    let store = state.inner().clone();
    if window.label() != "main" && !system_windows::permitted(window.label(), &request) {
        return Err("accessDenied".into());
    }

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
        let reveal = matches!(request, Request::Reveal { .. });
        let capture = matches!(request, Request::Capture { .. });
        let current = if matches!(request, Request::QuickContext) {
            locked.active_profile().ok().map(str::to_owned)
        } else {
            profile
        };
        let reset = matches!(request, Request::Logout | Request::DeleteProfile { .. });
        let result = locked.run(current.as_deref(), request, archive_path.as_deref())?;
        drop(locked);
        if reset {
            desktop_widget::clear(&app);
        }
        if capture {
            use tauri::Emitter;
            let _ = app.emit_to("main", "inbox-changed", current);
            #[cfg(windows)]
            if window.label() == "quick" {
                system_windows::return_focus(&app, &window);
            }
        }
        if reveal {
            let path = std::path::PathBuf::from(
                result
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("invalidPath"))?,
            );
            if path.is_file() {
                tauri_plugin_opener::reveal_item_in_dir(&path).or_else(|_| {
                    tauri_plugin_opener::open_path(path.parent().unwrap(), None::<&str>)
                })?;
            } else {
                tauri_plugin_opener::open_path(path, None::<&str>)?;
            }
            return Ok(Value::Null);
        }
        Ok(result)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn save_export(app: tauri::AppHandle, name: String, base64: String) -> Result<(), String> {
    use base64::{prelude::BASE64_STANDARD, Engine};
    use std::io::Write;

    tauri::async_runtime::spawn_blocking(move || {
        let (_, ext) = name.rsplit_once('.').ok_or("invalidPath")?;
        if !matches!(
            ext,
            "png"
                | "svg"
                | "json"
                | "csv"
                | "pdf"
                | "md"
                | "sql"
                | "yaml"
                | "xml"
                | "toml"
                | "webm"
                | "ogg"
                | "m4a"
                | "wav"
                | "srt"
                | "vtt"
        ) || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
        {
            return Err("invalidPath".to_string());
        }
        if let Some(file) = app
            .dialog()
            .file()
            .add_filter(ext, &[ext])
            .set_file_name(&name)
            .blocking_save_file()
        {
            let data = BASE64_STANDARD.decode(base64).map_err(|_| "invalidPath")?;
            let path = file.into_path().map_err(|_| "invalidPath")?;
            let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or("invalidPath")?)
                .map_err(|_| "storage")?;
            temp.write_all(&data).map_err(|_| "storage")?;
            temp.persist(path).map_err(|_| "storage")?;
        }
        Ok(())
    })
    .await
    .map_err(|_| "storage")?
}

#[tauri::command]
async fn open_link(url: String) -> Result<(), String> {
    let parsed = tauri::Url::parse(&url).map_err(|_| "invalidLink")?;

    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err("invalidLink".into());
    }

    tauri_plugin_opener::open_url(parsed.as_str(), None::<&str>).map_err(|_| "openLink".into())
}

// Tauri also reports BundleType::App for a bare macOS executable. The updater
// would replace its parent directory instead of an application bundle.
fn installed_app_path(exe: &std::path::Path) -> bool {
    let Some(dir) = exe.parent() else {
        return false;
    };

    dir.ends_with("Contents/MacOS")
        && dir.ancestors().nth(2).and_then(std::path::Path::extension) == Some("app".as_ref())
        && !exe.starts_with("/Volumes")
        && !exe.iter().any(|part| part == "AppTranslocation")
}

#[tauri::command]
fn is_installed_macos_app() -> bool {
    cfg!(target_os = "macos")
        && tauri::utils::platform::current_exe().is_ok_and(|exe| installed_app_path(&exe))
}

// WebKitGTK's DMABUF renderer leaves the window blank on X11 with the NVIDIA driver.
// Call this before any thread starts, since it changes the process environment.
#[cfg(target_os = "linux")]
fn disable_broken_renderer() {
    const RENDERER: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";

    let nvidia = std::path::Path::new("/proc/driver/nvidia/version").exists();
    let x11 = std::env::var_os("DISPLAY").is_some()
        && !std::env::var("GDK_BACKEND").is_ok_and(|value| value.starts_with("wayland"));

    if nvidia && x11 && std::env::var_os(RENDERER).is_none() {
        std::env::set_var(RENDERER, "1");
    }
}

fn main() -> anyhow::Result<()> {
    // The AppImage mount only exists for this invocation. Resolve its bundled sibling at launch.
    #[cfg(target_os = "linux")]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--mcp")) {
        use std::os::unix::process::CommandExt;
        let server = std::env::current_exe()?.with_file_name("inote-mcp");
        return Err(std::process::Command::new(server)
            .args(std::env::args_os().skip(2))
            .exec()
            .into());
    }

    let autostart = std::env::args_os().skip(1).any(|arg| arg == autostart::ARG);

    // GTK3 cannot report minimization, position windows or keep them on top under Wayland.
    // Prefer XWayland for the desktop widget. An explicit GDK_BACKEND still takes precedence.
    #[cfg(target_os = "linux")]
    {
        gtk::gdk::set_allowed_backends("x11,*");
        disable_broken_renderer();
    }

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().skip(1).any(|arg| arg == autostart::ARG) {
                window_state::restore_main(app);
            }
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg(autostart::ARG)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init());

    let app = if !cfg!(target_os = "macos") || is_installed_macos_app() {
        app.plugin(tauri_plugin_updater::Builder::new().build())
    } else {
        app
    };

    let app = app
        .manage(http::Pending::default())
        .invoke_handler(tauri::generate_handler![
            workspace,
            system_windows::system_window,
            system_windows::set_shortcut,
            sync::github_sync,
            save_export,
            notifications_enabled,
            open_link,
            is_installed_macos_app,
            autostart::autostart,
            desktop_widget::sync_widget,
            desktop_widget::auxiliary,
            desktop_widget::aux_ready,
            studio::studio,
            studio::audio_chunk,
            desktop_widget::widget_ready,
            desktop_widget::widget_rendered,
            desktop_widget::widget_action,
            http::send_http,
            http::cancel_http
        ])
        .build(tauri::generate_context!())?;

    let directory = app.path().app_local_data_dir()?;
    app.manage(sync::SyncService::new(&directory));
    let window_path = directory.join("window.json");
    app.manage(desktop_widget::Widget::load(directory.join("widget.json")));
    let mut store = Store::open(directory)?;
    let active = store.active_profile().ok().map(str::to_owned);
    store.run(
        active.as_deref(),
        Request::Agents {
            action: serde_json::json!({"type":"cancelUpdate"}),
        },
        None,
    )?;
    app.manage(Arc::new(Mutex::new(store)));
    system_windows::init(&app);

    app.run(window_state::track(window_path, autostart));
    Ok(())
}

#[test]
fn updates_only_target_installed_mac_bundles() {
    use std::path::Path;

    for path in [
        "/Applications/iNote.app/Contents/MacOS/inote",
        "/Users/test/Applications/iNote Beta.app/Contents/MacOS/inote",
    ] {
        assert!(installed_app_path(Path::new(path)), "{path}");
    }

    for path in [
        "/src/target/debug/inote",
        "/src/target/release/inote",
        "/src/Contents/MacOS/inote",
        "/Volumes/iNote/iNote.app/Contents/MacOS/inote",
        "/private/var/folders/x/AppTranslocation/abc/d/iNote.app/Contents/MacOS/inote",
    ] {
        assert!(!installed_app_path(Path::new(path)), "{path}");
    }
}
