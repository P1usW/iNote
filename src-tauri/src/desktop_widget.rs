use crate::{files, window_state};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::Mutex};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

pub const LABEL: &str = "desktop-widget";
const WIDTH: f64 = 312.0;

// Only the main window publishes snapshots. Timekeeping and all clock mutations stay in clocks.ts.
#[derive(Clone, Deserialize, Serialize)]
pub struct Snapshot {
    revision: u32,
    rows: Vec<Value>,
    appearance: Value,
}

#[derive(Default)]
struct State {
    snapshot: Option<Snapshot>,
    position: Option<PhysicalPosition<i32>>,
    minimized: bool,
    dismissed: bool,
    creating: bool,
    closing: bool,
}

impl State {
    fn visible(&self) -> Option<&Snapshot> {
        self.snapshot
            .as_ref()
            .filter(|s| self.minimized && !self.dismissed && !self.closing && !s.rows.is_empty())
    }
}

pub struct Widget {
    path: PathBuf,
    state: Mutex<State>,
}

impl Widget {
    pub fn load(path: PathBuf) -> Self {
        let position = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            path,
            state: Mutex::new(State {
                position,
                ..State::default()
            }),
        }
    }
}

fn display(window: &WebviewWindow, visible: bool) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNA};
        // Tauri's show() can take focus on subsequent shows, even with focused(false).
        // SAFETY: the handle belongs to the live widget. Only its visibility changes.
        unsafe {
            ShowWindow(window.hwnd()?.0, if visible { SW_SHOWNA } else { SW_HIDE });
        }
        Ok(())
    }
    #[cfg(not(windows))]
    if visible {
        window.show()
    } else {
        window.hide()
    }
}

fn refresh(app: &AppHandle) {
    let widget = app.state::<Widget>();
    let window = app.get_webview_window(LABEL);
    let snapshot = {
        let mut state = widget.state.lock().unwrap();
        let snapshot = state.visible().cloned();

        if window.is_none() {
            if snapshot.is_none() || state.creating {
                return;
            }

            state.creating = true;
        }

        snapshot
    };

    if let Some(window) = window {
        if snapshot.is_none() {
            let _ = display(&window, false);
        }

        let _ = window.emit_to(LABEL, "clock-snapshot", snapshot);
        return;
    }

    // WebView2 can deadlock when constructed synchronously inside a window event.
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html".into()))
            .title("iNote")
            .visible(false)
            .focused(false)
            .decorations(false)
            .resizable(false)
            .minimizable(false)
            .maximizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .disable_drag_drop_handler()
            .inner_size(WIDTH, 90.0)
            .build();

        let closing = {
            let widget = app.state::<Widget>();
            let mut state = widget.state.lock().unwrap();
            state.creating = false;
            state.closing
        };

        match result {
            Ok(window) if closing => {
                let _ = window.destroy();
            }
            Err(error) => eprintln!("Failed to create desktop widget: {error}"),
            _ => {}
        }
    });
}

pub fn set_minimized(app: &AppHandle, minimized: bool) {
    {
        let widget = app.state::<Widget>();
        let mut state = widget.state.lock().unwrap();

        // Linux reports the same transition twice. A repeat must not undo a dismissal.
        if state.minimized == minimized {
            return;
        }

        state.minimized = minimized;
        state.dismissed = false;
    }

    refresh(app);
}

#[tauri::command]
pub fn sync_widget(app: AppHandle, snapshot: Option<Snapshot>) {
    app.state::<Widget>().state.lock().unwrap().snapshot = snapshot;
    refresh(&app);
}

#[tauri::command]
pub fn widget_ready(app: AppHandle) {
    refresh(&app);
}

fn fits(p: PhysicalPosition<i32>, size: PhysicalSize<u32>, area: &PhysicalRect<i32, u32>) -> bool {
    let x = i64::from(p.x) - i64::from(area.position.x);
    let y = i64::from(p.y) - i64::from(area.position.y);

    x >= 0
        && y >= 0
        && x + i64::from(size.width) <= i64::from(area.size.width)
        && y + i64::from(size.height) <= i64::from(area.size.height)
}

#[tauri::command]
pub fn widget_rendered(window: WebviewWindow, revision: u32, height: f64) -> tauri::Result<()> {
    let widget = window.state::<Widget>();
    let saved = {
        let state = widget.state.lock().unwrap();
        if state.visible().map(|s| s.revision) != Some(revision) {
            return Ok(());
        }
        state.position
    };

    let size = tauri::LogicalSize::new(WIDTH, height.clamp(60.0, 320.0));
    let monitors = window.available_monitors()?;
    let saved = saved.filter(|p| {
        monitors
            .iter()
            .any(|m| fits(*p, size.to_physical(m.scale_factor()), m.work_area()))
    });

    let position = if saved.is_some() {
        saved
    } else {
        window.primary_monitor()?.map(|m| {
            let area = m.work_area();
            let size: PhysicalSize<u32> = size.to_physical(m.scale_factor());
            let gap = (20.0 * m.scale_factor()).round() as u32;

            PhysicalPosition::new(
                area.position.x + area.size.width.saturating_sub(size.width + gap) as i32,
                area.position.y + area.size.height.saturating_sub(size.height + gap) as i32,
            )
        })
    };

    if let Some(position) = position {
        window.set_position(position)?;
    }

    // GTK shrinks a fixed-size window to its size request and ignores the requested size.
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::WidgetExt;

        let target = window.clone();
        window.run_on_main_thread(move || {
            if let Ok(gtk_window) = target.gtk_window() {
                gtk_window.set_size_request(size.width as i32, size.height.ceil() as i32);
            }
        })?;
    }

    window.set_size(size)?;
    if !window.is_visible()? {
        display(&window, true)?;
    }

    Ok(())
}

#[tauri::command]
pub fn widget_action(
    app: AppHandle,
    revision: u32,
    mode: String,
    action: String,
) -> tauri::Result<()> {
    let widget = app.state::<Widget>();
    {
        let mut state = widget.state.lock().unwrap();
        let Some(snapshot) = state.visible() else {
            return Ok(());
        };

        if snapshot.revision != revision || !snapshot.rows.iter().any(|row| row["mode"] == mode) {
            return Ok(());
        }

        if action == "hide" {
            state.dismissed = true;
        }
    }

    if action == "hide" {
        refresh(&app);
    } else if action == "open" || action == "task" {
        window_state::restore_main(&app);
    }

    app.emit_to(
        "main",
        "clock-action",
        json!({ "revision":revision, "mode":mode, "action":action }),
    )
}

pub fn handle_event(app: &AppHandle, event: WindowEvent) {
    let widget = app.state::<Widget>();
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            widget.state.lock().unwrap().dismissed = true;
            refresh(app);
        }
        WindowEvent::Moved(position)
            if app
                .get_webview_window(LABEL)
                .is_some_and(|w| w.is_visible().unwrap_or(false)) =>
        {
            widget.state.lock().unwrap().position = Some(position);
        }
        _ => {}
    }
}

pub fn shutdown(app: &AppHandle) {
    let widget = app.state::<Widget>();
    let position = {
        let mut state = widget.state.lock().unwrap();
        state.closing = true;
        state.position
    };

    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.destroy();
    }

    if let Some(position) = position {
        let path = &widget.path;
        if let Err(error) = files::write(path, &json!(position).to_string(), !path.exists()) {
            eprintln!("Failed to save widget position: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shows_eligible_clocks_until_dismissed() {
        let mut state = State {
            minimized: true,
            ..State::default()
        };
        assert!(state.visible().is_none());

        state.snapshot = Some(Snapshot {
            revision: 1,
            rows: vec![json!({"mode":"watch"})],
            appearance: Value::Null,
        });
        assert!(state.visible().is_some());
        state.dismissed = true;
        assert!(state.visible().is_none());
        state.dismissed = false;
        state.minimized = false;
        assert!(state.visible().is_none());
        state.minimized = true;
        state.closing = true;
        assert!(state.visible().is_none());
    }

    #[test]
    fn requires_widget_to_fit_the_work_area_even_on_a_negative_origin() {
        let area = PhysicalRect {
            position: (-1920, 0).into(),
            size: (1920, 1040).into(),
        };
        assert!(fits((-322, 940).into(), (312, 90).into(), &area));
        assert!(!fits((-322, 940).into(), (312, 145).into(), &area));
        assert!(!fits((20, 20).into(), (312, 90).into(), &area));
    }
}
