use super::*;
use tauri::{AppHandle, Emitter, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{Shortcut, ShortcutState};

#[cfg(target_os = "linux")]
pub(crate) mod portal;

pub fn permitted(label: &str, request: &Request) -> bool {
    if label == "quick" {
        return matches!(request, Request::Capture { .. } | Request::QuickContext);
    }
    label.starts_with("document-")
        && matches!(
            request,
            Request::Bootstrap
                | Request::List
                | Request::ReadDraft { .. }
                | Request::SaveDraft { .. }
                | Request::CopyDraft { .. }
                | Request::MarkOpened { .. }
                | Request::Revision
                | Request::Read { .. }
                | Request::LocalState { .. }
                | Request::Search { .. }
                | Request::IndexBatch
        )
}

#[derive(Default)]
struct Current(Mutex<[Option<Shortcut>; 2]>);

#[cfg(windows)]
#[derive(Default)]
struct PreviousWindow(Mutex<Option<(usize, u32)>>);

#[cfg(windows)]
fn remember_focus(app: &AppHandle, quick: &WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };

    let previous = app.state::<PreviousWindow>();
    let Ok(mut saved) = previous.0.lock() else {
        return;
    };
    // SAFETY: the OS supplies the handle. Only its identity is kept between calls.
    unsafe {
        let current = GetForegroundWindow();
        if !current.is_null() && quick.hwnd().is_ok_and(|hwnd| hwnd.0 != current) {
            let mut pid = 0;
            GetWindowThreadProcessId(current, &mut pid);
            *saved = Some((current as usize, pid));
        }
    }
}

#[cfg(windows)]
pub fn return_focus(app: &AppHandle, quick: &WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow,
    };

    let previous = app.state::<PreviousWindow>();
    let Some((handle, pid)) = previous.0.lock().ok().and_then(|mut saved| saved.take()) else {
        return;
    };
    let target = handle as windows_sys::Win32::Foundation::HWND;
    // SAFETY: check the owning process again. Never take focus from another app
    // if the user has switched away while the note was being saved.
    unsafe {
        let mut owner = 0;
        if quick
            .hwnd()
            .is_ok_and(|hwnd| hwnd.0 == GetForegroundWindow())
            && GetWindowThreadProcessId(target, &mut owner) != 0
            && owner == pid
            && IsWindowVisible(target) != 0
        {
            SetForegroundWindow(target);
        }
    }
}

pub fn init(app: &tauri::App) {
    app.manage(Current::default());
    #[cfg(windows)]
    app.manage(PreviousWindow::default());
    #[cfg(target_os = "linux")]
    if portal::wayland() {
        app.manage(portal::Portal::default());
        return;
    }
    let plugin = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, key, event| {
            if event.state() == ShortcutState::Pressed {
                if let Ok(keys) = app.state::<Current>().0.try_lock() {
                    if let Some(i) = keys.iter().position(|k| k.as_ref() == Some(key)) {
                        let _ = app.emit_to("main", ["quick-request", "screen-request"][i], ());
                    }
                }
            }
        })
        .build();
    if let Err(e) = app.handle().plugin(plugin) {
        eprintln!("Global shortcut unavailable: {e}");
    }
}

#[tauri::command]
pub async fn set_shortcut(
    app: AppHandle,
    key: String,
    screen: Option<String>,
) -> Result<(), String> {
    let screen = screen.unwrap_or_default();
    if !key.is_empty() && key == screen {
        return Err("shortcutUnavailable".into());
    }
    #[cfg(target_os = "linux")]
    if portal::wayland() {
        return portal::bind(app, key, screen)
            .await
            .map_err(|_| "shortcutUnavailable".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || -> anyhow::Result<()> {
        let current = app.state::<Current>();
        let mut old = current.0.lock().map_err(|_| anyhow::anyhow!("storage"))?;
        let parse = |s: String| {
            if s.is_empty() {
                Ok(None)
            } else {
                s.parse::<Shortcut>().map(Some)
            }
        };
        let next = [parse(key)?, parse(screen)?];
        anyhow::ensure!(
            next[0].is_none() || next[0] != next[1],
            "shortcutUnavailable"
        );
        if *old == next {
            return Ok(());
        }
        let manager = app
            .try_state::<tauri_plugin_global_shortcut::GlobalShortcut<tauri::Wry>>()
            .ok_or_else(|| anyhow::anyhow!("shortcutUnavailable"))?;
        let mut added = Vec::new();
        let mut removed = Vec::new();
        for &new in next.iter().flatten().filter(|k| !old.contains(&Some(**k))) {
            if let Err(e) = manager.register(new) {
                for key in added {
                    let _ = manager.unregister(key);
                }
                return Err(e.into());
            }
            added.push(new);
        }
        for &prev in old.iter().flatten().filter(|k| !next.contains(&Some(**k))) {
            if let Err(e) = manager.unregister(prev) {
                for key in removed {
                    let _ = manager.register(key);
                }
                for key in added {
                    let _ = manager.unregister(key);
                }
                return Err(e.into());
            }
            removed.push(prev);
        }
        *old = next;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|_| "shortcutUnavailable".to_string())
}

#[tauri::command]
pub async fn system_window(
    app: AppHandle,
    window: WebviewWindow,
    label: String,
    action: String,
    placement: Option<window_state::Placement>,
    background: Option<bool>,
) -> Result<(), String> {
    let main = window.label() == "main";
    if !(main
        && (label == "quick"
            || (label.starts_with("document-")
                && label.len() == 45
                && label
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-')))
        || label == "main" && action == "focus")
    {
        return Err("accessDenied".into());
    }
    let result = (|| -> anyhow::Result<()> {
        let existing = app.get_webview_window(&label);
        if action == "close" {
            if let Some(win) = existing {
                win.destroy()?;
            }
            return Ok(());
        }
        let win = if let Some(win) = existing {
            win
        } else {
            anyhow::ensure!(action == "create", "missingWindow");
            let quick = label == "quick";
            let builder =
                WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
                    .title("iNote")
                    .disable_drag_drop_handler()
                    .visible(false)
                    .focused(false)
                    .center();
            let win = if quick {
                builder
                    .inner_size(470., 240.)
                    .min_inner_size(340., 180.)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .build()?
            } else {
                builder
                    .inner_size(1000., 700.)
                    .min_inner_size(600., 440.)
                    .build()?
            };
            if let Some(pos) = placement {
                pos.restore(&win, false);
            }
            win
        };
        #[cfg(windows)]
        if label == "quick" {
            remember_focus(&app, &win);
        }
        if label.starts_with("document-") && action == "create" && window.is_minimized()? {
            win.minimize()?;
            win.show()?;
            return Ok(());
        }
        win.show()?;
        if label == "quick" {
            let _ = app.emit_to("quick", "quick-focus", ());
        }
        if !background.unwrap_or(false) {
            win.unminimize()?;
            win.set_focus()?;
        }
        Ok(())
    })();
    result.map_err(|e| e.to_string())
}

pub fn shutdown(app: &AppHandle) {
    for (name, win) in app.webview_windows() {
        if name.starts_with("document-") || name == "quick" {
            let _ = win.destroy();
        }
    }
}
