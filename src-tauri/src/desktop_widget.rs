use crate::{files, window_state, Shared};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::Mutex,
};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

pub const LABEL: &str = "desktop-widget-";
const MODES: [&str; 7] = [
    "countdown",
    "watch",
    "tracking",
    "recorder",
    "worldClock",
    "calendar",
    "quick",
];
#[derive(Clone, Deserialize, Serialize)]
pub struct Snapshot {
    profile: String,
    revision: u32,
    rows: Vec<Value>,
    appearance: Value,
}
#[derive(Default)]
struct State {
    snapshot: Option<Snapshot>,
    minimized: bool,
    closing: bool,
    creating: HashSet<String>,
    positions: HashMap<String, PhysicalPosition<i32>>,
    legacy: Option<PhysicalPosition<i32>>,
    extra: HashMap<String, Value>,
}
impl State {
    fn visible(&self, mode: &str) -> Option<Snapshot> {
        let source = self.snapshot.as_ref()?;
        let row = source.rows.iter().find(|r| r["mode"] == mode)?;
        if self.closing || (!self.minimized && row["style"]["always"] != true) {
            return None;
        }
        Some(Snapshot {
            rows: vec![row.clone()],
            ..source.clone()
        })
    }
}

pub struct Widget {
    path: PathBuf,
    state: Mutex<State>,
}
impl Widget {
    pub fn load(path: PathBuf) -> Self {
        let bytes = fs::read(&path).unwrap_or_default();
        let legacy = serde_json::from_slice(&bytes).ok();
        let positions = serde_json::from_slice(&bytes).unwrap_or_default();
        Self {
            path,
            state: Mutex::new(State {
                positions,
                legacy,
                ..Default::default()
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
    for mode in MODES {
        let label = format!("{LABEL}{mode}");
        let window = app.get_webview_window(&label);
        let snapshot = {
            let mut state = widget.state.lock().unwrap();
            let snapshot = state.visible(mode);
            if window.is_none() && (snapshot.is_none() || !state.creating.insert(label.clone())) {
                continue;
            }
            snapshot
        };
        if let Some(window) = window {
            if snapshot.is_none() {
                let _ = display(&window, false);
            }
            let _ = window.emit_to(label.as_str(), "clock-snapshot", snapshot);
            continue;
        }
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let builder =
                WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
                    .title("iNote")
                    .visible(false)
                    .focused(false)
                    .decorations(false)
                    .resizable(false)
                    .minimizable(false)
                    .maximizable(false)
                    .skip_taskbar(true)
                    .disable_drag_drop_handler()
                    .inner_size(312., 90.);
            #[cfg(not(target_os = "macos"))]
            let builder = builder.transparent(true);
            let result = builder.build();
            let closing = {
                let widget = app.state::<Widget>();
                let mut state = widget.state.lock().unwrap();
                state.creating.remove(&label);
                state.closing
            };
            match result {
                Ok(window) if closing => {
                    let _ = window.destroy();
                }
                Err(e) => eprintln!("Widget: {e}"),
                _ => {}
            }
        });
    }
}
pub fn set_minimized(app: &AppHandle, minimized: bool) {
    app.state::<Widget>().state.lock().unwrap().minimized = minimized;
    refresh(app);
}
#[tauri::command]
pub fn sync_widget(app: AppHandle, snapshot: Option<Snapshot>) {
    app.state::<Widget>().state.lock().unwrap().snapshot = snapshot;
    refresh(&app)
}
#[tauri::command]
pub fn widget_ready(app: AppHandle) {
    refresh(&app)
}

fn fits(p: PhysicalPosition<i32>, size: PhysicalSize<u32>, area: &PhysicalRect<i32, u32>) -> bool {
    let x = i64::from(p.x) - i64::from(area.position.x);
    let y = i64::from(p.y) - i64::from(area.position.y);

    x >= 0
        && y >= 0
        && x + i64::from(size.width) <= i64::from(area.size.width)
        && y + i64::from(size.height) <= i64::from(area.size.height)
}

fn snap(
    mut p: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    area: &PhysicalRect<i32, u32>,
) -> PhysicalPosition<i32> {
    let left = area.position.x;
    let top = area.position.y;
    let right = left + area.size.width.saturating_sub(size.width) as i32;
    let bottom = top + area.size.height.saturating_sub(size.height) as i32;
    if p.x.abs_diff(left) < 12 {
        p.x = left
    } else if p.x.abs_diff(right) < 12 {
        p.x = right
    }
    if p.y.abs_diff(top) < 12 {
        p.y = top
    } else if p.y.abs_diff(bottom) < 12 {
        p.y = bottom
    }
    p
}

#[tauri::command]
pub fn widget_rendered(
    window: WebviewWindow,
    revision: u32,
    height: f64,
    delta: Option<[i32; 2]>,
    reset: Option<bool>,
) -> tauri::Result<()> {
    let mode = window.label().trim_start_matches(LABEL);
    let widget = window.state::<Widget>();
    let (snapshot, mut saved) = {
        let mut state = widget.state.lock().unwrap();
        let Some(snapshot) = state.visible(mode).filter(|s| s.revision == revision) else {
            return Ok(());
        };
        let key = format!("{}-{mode}", snapshot.profile);
        if reset == Some(true) {
            state.positions.remove(&key);
        }
        let saved = state
            .positions
            .get(&key)
            .copied()
            .or_else(|| state.legacy.take());
        (snapshot, saved)
    };
    let style = &snapshot.rows[0]["style"];
    if let (Some([x, y]), Some(p)) = (delta, saved.as_mut()) {
        if style["locked"] != true {
            p.x = p.x.saturating_add(x);
            p.y = p.y.saturating_add(y);
        }
    }
    let width = style["width"].as_f64().unwrap_or(312.).clamp(240., 600.);
    let size = tauri::LogicalSize::new(width, height.clamp(48., 600.));
    let monitors = window.available_monitors()?;
    let saved = saved.filter(|p| {
        monitors
            .iter()
            .any(|m| fits(*p, size.to_physical(m.scale_factor()), m.work_area()))
    });
    let position = saved.or_else(|| {
        window.primary_monitor().ok().flatten().map(|m| {
            let area = m.work_area();
            let size: PhysicalSize<u32> = size.to_physical(m.scale_factor());
            let i = MODES.iter().position(|k| *k == mode).unwrap_or_default() as u32;
            let offset = ((20. + i as f64 * 98.) * m.scale_factor()) as u32;
            PhysicalPosition::new(
                area.position.x + area.size.width.saturating_sub(size.width + 20) as i32,
                area.position.y + area.size.height.saturating_sub(size.height + offset) as i32,
            )
        })
    });
    if let Some(position) = position {
        if window.outer_position().ok() != Some(position) {
            window.set_position(position)?;
        }
        widget
            .state
            .lock()
            .unwrap()
            .positions
            .insert(format!("{}-{mode}", snapshot.profile), position);
    }
    window.set_always_on_top(style["top"] != false)?;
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
    if widget
        .state
        .lock()
        .unwrap()
        .visible(mode)
        .is_some_and(|s| s.revision == revision)
        && !window.is_visible()?
    {
        display(&window, true)?;
    }

    Ok(())
}

#[tauri::command]
pub fn widget_action(
    window: WebviewWindow,
    revision: u32,
    mode: String,
    action: String,
) -> tauri::Result<()> {
    if window.label() != format!("{LABEL}{mode}") {
        return Ok(());
    }
    let app = window.app_handle();
    if !app
        .state::<Widget>()
        .state
        .lock()
        .unwrap()
        .visible(&mode)
        .is_some_and(|s| s.revision == revision)
    {
        return Ok(());
    }
    if action == "open" || action == "task" || action == "inbox" {
        window_state::restore_main(app);
    }
    app.emit_to(
        "main",
        "clock-action",
        json!({"revision":revision,"mode":mode,"action":action}),
    )
}

pub fn handle_event(app: &AppHandle, label: &str, event: WindowEvent) {
    let widget = app.state::<Widget>();
    if matches!(event, WindowEvent::Destroyed) {
        widget.state.lock().unwrap().extra.remove(label);
        return;
    }
    let Some(mode) = label.strip_prefix(LABEL) else {
        return;
    };
    let Some(window) = app.get_webview_window(label) else {
        return;
    };
    let Some(snapshot) = widget.state.lock().unwrap().visible(mode) else {
        return;
    };
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = widget_action(window, snapshot.revision, mode.into(), "hide".into());
        }
        WindowEvent::Moved(mut p) if window.is_visible().unwrap_or(false) => {
            if let (Ok(Some(m)), Ok(size)) = (window.current_monitor(), window.outer_size()) {
                let target = snap(p, size, m.work_area());
                if p != target {
                    p = target;
                    let _ = window.set_position(p);
                }
            }
            widget
                .state
                .lock()
                .unwrap()
                .positions
                .insert(format!("{}-{mode}", snapshot.profile), p);
        }
        _ => {}
    }
}
#[tauri::command]
pub async fn auxiliary(
    app: AppHandle,
    profile: String,
    id: String,
    payload: Option<Value>,
    monitor: Option<usize>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || -> anyhow::Result<()> {
        anyhow::ensure!(
            app.state::<Shared>()
                .lock()
                .map_err(|_| anyhow::anyhow!("storage"))?
                .active_profile()?
                == profile,
            "sessionChanged"
        );
        let audience = id == "audience";
        anyhow::ensure!(
            audience
                || id
                    .strip_prefix("pin-")
                    .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok()),
            "invalidPath"
        );
        let current = app.get_webview_window(&id);
        let Some(payload) = payload else {
            if let Some(win) = current {
                win.destroy()?;
            }
            return Ok(());
        };
        let widget = app.state::<Widget>();
        widget
            .state
            .lock()
            .unwrap()
            .extra
            .insert(id.clone(), payload.clone());
        if let Some(win) = current {
            win.emit_to(id.as_str(), "aux-data", payload)?;
            if let Some(index) = monitor.filter(|_| audience) {
                if let Some(m) = win.available_monitors()?.get(index) {
                    if win
                        .current_monitor()?
                        .is_none_or(|current| current.position() != m.position())
                    {
                        win.set_fullscreen(false)?;
                        win.set_position(*m.position())?;
                        win.set_fullscreen(true)?;
                    }
                }
            }
        } else {
            let win = WebviewWindowBuilder::new(&app, &id, WebviewUrl::App("index.html".into()))
                .title("iNote")
                .always_on_top(!audience)
                .focused(false)
                .visible(false)
                .inner_size(600., 400.)
                .build()?;
            if let Some(m) = win
                .available_monitors()?
                .get(monitor.unwrap_or_default())
                .filter(|_| audience)
            {
                win.set_position(*m.position())?;
                win.set_fullscreen(true)?;
            }
            if widget.state.lock().unwrap().extra.contains_key(&id) {
                win.show()?;
            } else {
                win.destroy()?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn aux_ready(window: WebviewWindow) -> Option<Value> {
    window
        .state::<Widget>()
        .state
        .lock()
        .unwrap()
        .extra
        .get(window.label())
        .cloned()
}
pub fn clear(app: &AppHandle) {
    let widget = app.state::<Widget>();
    {
        let mut state = widget.state.lock().unwrap();
        state.extra.clear();
        state.snapshot = None;
    }
    for (label, win) in app.webview_windows() {
        if label.starts_with(LABEL) || label == "audience" || label.starts_with("pin-") {
            let _ = win.destroy();
        }
    }
}
pub fn shutdown(app: &AppHandle) {
    let widget = app.state::<Widget>();
    let positions = {
        let mut state = widget.state.lock().unwrap();
        state.closing = true;
        state.positions.clone()
    };
    clear(app);
    if !positions.is_empty() {
        let path = &widget.path;
        if let Err(e) = files::write(path, &json!(positions).to_string(), !path.exists()) {
            eprintln!("Widget positions: {e}");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visibility_is_per_widget() {
        let mut state = State {
            snapshot: Some(Snapshot {
                profile: "a".into(),
                revision: 1,
                appearance: Value::Null,
                rows: vec![
                    json!({"mode":"watch","style":{"always":true}}),
                    json!({"mode":"recorder"}),
                ],
            }),
            ..Default::default()
        };
        assert!(state.visible("watch").is_some());
        assert!(state.visible("recorder").is_none());
        state.minimized = true;
        assert!(state.visible("recorder").is_some());
        state.closing = true;
        assert!(state.visible("watch").is_none());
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
