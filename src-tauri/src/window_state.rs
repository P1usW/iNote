use crate::{desktop_widget, files};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, RunEvent, WebviewWindow,
    WindowEvent,
};

#[derive(Default, Deserialize, Serialize)]
pub(crate) struct Placement {
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    maximized: bool,
}

impl Placement {
    fn load(path: &Path) -> Option<Self> {
        let saved: Self = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        (saved.size.width > 0 && saved.size.height > 0).then_some(saved)
    }

    fn save(&self, path: &Path) -> anyhow::Result<()> {
        files::write(path, &serde_json::to_string(self)?, !path.exists())
    }

    fn has_visible_title_bar(&self, area: &PhysicalRect<i32, u32>) -> bool {
        let x = i64::from(self.position.x) - i64::from(area.position.x);
        let y = i64::from(self.position.y) - i64::from(area.position.y);

        // Allow for the invisible Windows border but keep a draggable area on screen.
        x + i64::from(self.size.width) >= 64
            && x + 64 <= i64::from(area.size.width)
            && y >= -8
            && y + 32 <= i64::from(area.size.height)
    }

    pub(crate) fn restore(&self, window: &WebviewWindow, minimized: bool) {
        if let Ok(monitors) = window.available_monitors() {
            if monitors
                .iter()
                .any(|m| self.has_visible_title_bar(m.work_area()))
            {
                let _ = window.set_position(self.position);
            }

            if monitors
                .iter()
                .any(|m| self.size.width <= m.size().width && self.size.height <= m.size().height)
            {
                let _ = window.set_size(self.size);
            }
        }

        if self.maximized && !minimized {
            let _ = window.maximize();
        }
    }

    fn capture(&mut self, window: &WebviewWindow) -> tauri::Result<()> {
        // Fullscreen is a separate preference. Keep the last normal bounds behind it.
        if window.is_minimized()? || window.is_fullscreen()? {
            return Ok(());
        }

        self.maximized = window.is_maximized()?;

        if self.maximized {
            return Ok(());
        }

        let size = window.inner_size()?;

        if size.width > 0 && size.height > 0 {
            self.size = size;
            self.position = window.outer_position()?;
        }

        Ok(())
    }
}

pub fn restore_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn show_minimized(window: &WebviewWindow) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_SHOWMINNOACTIVE};

        // Showing and then minimizing flashes the main window and takes focus.
        // SAFETY: this live webview owns the HWND on the event loop thread.
        unsafe {
            ShowWindow(window.hwnd()?.0, SW_SHOWMINNOACTIVE);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        window.minimize()?;
        window.show()
    }
}

// GTK reports minimization separately from focus, and tao does not forward that event.
#[cfg(target_os = "linux")]
fn watch_minimized(window: &WebviewWindow) -> tauri::Result<()> {
    use gtk::{gdk::WindowState, glib::Propagation, prelude::*};

    let app = window.app_handle().clone();

    window
        .gtk_window()?
        .connect_window_state_event(move |_, event| {
            if event.changed_mask().contains(WindowState::ICONIFIED) {
                let minimized = event.new_window_state().contains(WindowState::ICONIFIED);
                desktop_widget::set_minimized(&app, minimized);
            }

            Propagation::Proceed
        });

    Ok(())
}

pub fn track(path: PathBuf, autostart: bool) -> impl FnMut(&AppHandle, RunEvent) {
    let mut state = Placement::default();
    let mut changed = false;
    let mut minimized = false;
    let mut deferred = autostart;

    move |app, event| match event {
        RunEvent::Ready => {
            let window = app.get_webview_window("main").expect("missing main window");

            #[cfg(target_os = "linux")]
            if let Err(error) = watch_minimized(&window) {
                eprintln!("Failed to watch the main window state: {error}");
            }

            if let Some(saved) = Placement::load(&path) {
                state = saved;
                state.restore(&window, autostart);
            }

            deferred = autostart && show_minimized(&window).is_ok();

            if !deferred {
                window.show().expect("failed to show main window");
            }
            changed = true;
        }
        RunEvent::WindowEvent {
            label,
            event: WindowEvent::Destroyed,
            ..
        } if label == "main" => {
            desktop_widget::shutdown(app);
            crate::system_windows::shutdown(app);
        }
        RunEvent::WindowEvent { label, event, .. }
            if label.starts_with(desktop_widget::LABEL)
                || label == "audience"
                || label.starts_with("pin-") =>
        {
            desktop_widget::handle_event(app, &label, event);
        }
        RunEvent::WindowEvent {
            label,
            event:
                WindowEvent::Moved(_)
                | WindowEvent::Resized(_)
                | WindowEvent::Focused(_)
                | WindowEvent::CloseRequested { .. },
            ..
        } if label == "main" => changed = true,
        // On Windows a move can arrive before the maximized flag changes.
        RunEvent::MainEventsCleared if changed => {
            changed = false;

            if let Some(window) = app.get_webview_window("main") {
                let current = window.is_minimized().unwrap_or(minimized);

                // GTK may acknowledge the initial minimize after the first event batch.
                if deferred && !minimized && !current && !window.is_focused().unwrap_or(false) {
                    return;
                }

                if current != minimized {
                    minimized = current;
                    desktop_widget::set_minimized(app, minimized);
                }

                if minimized {
                    return;
                }

                if deferred {
                    deferred = false;
                    // Synchronize Tauri's visibility flag after a native minimized launch.
                    let _ = window.show();

                    if state.maximized {
                        let _ = window.maximize();
                        return;
                    }
                }

                let _ = state.capture(&window);
            }
        }
        RunEvent::Exit if state.size.width > 0 => {
            if let Err(error) = state.save(&path) {
                eprintln!("Failed to save window state: {error}");
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_position_on_a_connected_monitor_to_the_left() {
        let placement = Placement {
            position: (-1100, 40).into(),
            size: (900, 600).into(),
            maximized: false,
        };
        let mut area = PhysicalRect {
            position: (-1920, 0).into(),
            size: (1920, 1040).into(),
        };

        assert!(placement.has_visible_title_bar(&area));

        area.position.x = 0;
        assert!(!placement.has_visible_title_bar(&area));
    }

    #[test]
    fn remembers_normal_bounds_while_maximized() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("window.json");
        assert!(Placement::load(&path).is_none());

        fs::write(&path, "{")?;
        assert!(Placement::load(&path).is_none());

        let placement = Placement {
            position: (4070, 57).into(),
            size: (970, 619).into(),
            maximized: true,
        };
        placement.save(&path)?;

        let saved = Placement::load(&path).unwrap();
        assert_eq!(saved.position, placement.position);
        assert_eq!(saved.size, placement.size);
        assert!(saved.maximized);
        Ok(())
    }
}
