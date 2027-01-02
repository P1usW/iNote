use crate::{audio, files, store::Store, Shared};
use anyhow::{ensure, Context, Result};
use base64::{prelude::BASE64_STANDARD as B64, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    io::{Cursor, Write},
};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
use xcap::{image, Monitor, Window};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Task {
    List {
        kind: String,
    },
    Delete {
        kind: String,
        id: String,
    },
    Save {
        row: Value,
        new: bool,
    },
    Sources,
    Capture {
        target: String,
        id: u32,
        delay: u64,
    },
    Image {
        data: String,
        action: String,
    },
    History {
        row: Value,
        data: String,
    },
    Read {
        id: String,
    },
    Import {
        id: String,
        asset: String,
        data: Option<String>,
    },
    Append {
        id: String,
        asset: String,
        data: String,
    },
    Decode {
        id: String,
        asset: String,
    },
    SaveRecording {
        id: String,
        asset: String,
        ext: String,
    },
    DiscardRecording {
        id: String,
        asset: String,
    },
    Render {
        id: String,
        clips: Vec<audio::Clip>,
    },
    Export {
        id: String,
        from: f64,
        to: f64,
        mp3: bool,
        quality: u32,
    },
}

fn store<T>(app: &AppHandle, p: &str, action: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
    let shared = app.state::<Shared>();
    let locked = shared.lock().map_err(|_| anyhow::anyhow!("storage"))?;
    ensure!(locked.active_profile()? == p, "sessionChanged");
    action(&locked)
}

#[tauri::command]
pub async fn audio_chunk(
    app: AppHandle,
    profile: String,
    id: String,
    start: u64,
) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<_> {
        let dir = store(&app, &profile, |s| s.media_root(&profile, &id, "audio"))?;
        let data = audio::chunk(&dir, start)?;
        store(&app, &profile, |_| Ok(tauri::ipc::Response::new(data)))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn studio(app: AppHandle, profile: String, task: Task) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<Value> {
        store(&app, &profile, |_| Ok(()))?;
        let result = run(&app, &profile, task)?;
        store(&app, &profile, |_| Ok(result))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

fn capture(app: &AppHandle, p: &str, kind: &str, id: u32, delay: u64) -> Result<Value> {
    let main = app.get_webview_window("main").context("missingWindow")?;
    main.hide()?;
    let result = (|| -> Result<_> {
        std::thread::sleep(std::time::Duration::from_millis(delay.min(30) * 1000 + 260));
        store(app, p, |_| Ok(()))?;
        #[cfg(target_os = "linux")]
        if kind == "portal" {
            return tauri::async_runtime::block_on(crate::system_windows::portal::screenshot());
        }
        let img = if kind == "window" {
            Window::all()?
                .into_iter()
                .find(|w| w.id().ok() == Some(id))
                .context("missingWindow")?
                .capture_image()?
        } else {
            Monitor::all()?
                .into_iter()
                .find(|w| w.id().ok() == Some(id))
                .context("missingMonitor")?
                .capture_image()?
        };
        let mut bytes = Cursor::new(Vec::new());
        img.write_to(&mut bytes, image::ImageFormat::Png)?;
        Ok(bytes.into_inner())
    })();
    main.show()?;
    main.set_focus()?;
    Ok(json!(B64.encode(result?)))
}
fn run(app: &AppHandle, p: &str, task: Task) -> Result<Value> {
    let root = |id: &str| store(app, p, |s| s.media_root(p, id, "audio"));
    match task {
        Task::List { kind } => return store(app, p, |s| s.media_list(p, &kind)),
        Task::Delete { kind, id } => store(app, p, |s| s.delete_media(p, &id, &kind))?,
        Task::Save { row, new } => store(app, p, |s| s.save_media(p, "audio", &row, new, None))?,
        Task::History { row, data } => {
            let bytes = B64.decode(data)?;
            ensure!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "invalidImage");
            store(app, p, |s| {
                s.save_media(p, "screen", &row, true, Some(&bytes))
            })?;
        }
        Task::Read { id } => {
            let dir = store(app, p, |s| s.media_root(p, &id, "screen"))?;
            return Ok(json!(
                B64.encode(fs::read(files::child(&dir, "image.png")?)?)
            ));
        }
        Task::Sources => {
            let mut sources = Vec::new();
            #[cfg(target_os = "linux")]
            if crate::system_windows::portal::wayland() {
                sources.push(json!({"target":"portal","id":0,"name":"XDG Desktop Portal"}));
            }
            for m in Monitor::all().unwrap_or_default() {
                if let Ok(id) = m.id() {
                    sources.push(json!({"target":"monitor","id":id,"name":format!("{} · {} × {}",m.name().unwrap_or_default(),m.width().unwrap_or_default(),m.height().unwrap_or_default())}));
                }
            }
            for w in Window::all().unwrap_or_default() {
                if let (Ok(id), Ok(name)) = (w.id(), w.title()) {
                    if !name.trim().is_empty()
                        && !w.is_minimized().unwrap_or(false)
                        && w.pid().ok() != Some(std::process::id())
                    {
                        sources.push(json!({"target":"window","id":id,"name":name}));
                    }
                }
            }
            return Ok(json!(sources));
        }
        Task::Capture { target, id, delay } => return capture(app, p, &target, id, delay),
        Task::Image { data, action } => {
            let bytes = B64.decode(data)?;
            if action == "copy" {
                let rgba = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)?
                    .to_rgba8();
                // X11 needs a live clipboard owner after set_image returns.
                #[cfg(target_os = "linux")]
                static OWNER: std::sync::Mutex<Option<arboard::Clipboard>> =
                    std::sync::Mutex::new(None);
                let mut clipboard = arboard::Clipboard::new()?;
                clipboard.set_image(arboard::ImageData {
                    width: rgba.width() as usize,
                    height: rgba.height() as usize,
                    bytes: rgba.into_raw().into(),
                })?;
                #[cfg(target_os = "linux")]
                {
                    *OWNER.lock().unwrap() = Some(clipboard);
                }
            } else {
                let Some(file) = app
                    .dialog()
                    .file()
                    .add_filter("PNG", &["png"])
                    .set_file_name("iNote.png")
                    .blocking_save_file()
                else {
                    return Ok(json!(false));
                };
                let path = file.into_path()?;
                let mut tmp =
                    tempfile::NamedTempFile::new_in(path.parent().context("invalidPath")?)?;
                tmp.write_all(&bytes)?;
                store(app, p, |_| Ok(()))?;
                tmp.persist(path)?;
            }
            return Ok(json!(true));
        }
        Task::Append { id, asset, data } => {
            let bytes = B64.decode(data)?;
            let path = audio::asset(&root(&id)?, &asset, "source")?;
            let mut output = fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(path)?;
            let size = output.metadata()?.len();
            if let Err(e) = output.write_all(&bytes) {
                // A failed append can be retried by the recorder.
                output.set_len(size)?;
                return Err(e.into());
            }
        }
        Task::DiscardRecording { id, asset } => {
            store(app, p, |s| s.discard_recording(p, &id, &asset))?;
        }
        Task::SaveRecording { id, asset, ext } => {
            ensure!(
                matches!(ext.as_str(), "webm" | "ogg" | "m4a" | "wav"),
                "invalidPath"
            );
            let Some(file) = app
                .dialog()
                .file()
                .add_filter(&ext, &[&ext])
                .set_file_name(format!("voice.{ext}"))
                .blocking_save_file()
            else {
                return Ok(json!(false));
            };
            let path = file.into_path()?;
            let mut source = fs::File::open(audio::asset(&root(&id)?, &asset, "source")?)?;
            let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("invalidPath")?)?;
            std::io::copy(&mut source, &mut tmp)?;
            store(app, p, |_| Ok(()))?;
            tmp.persist(path)?;
            return Ok(json!(true));
        }
        Task::Import { id, asset, data } => {
            let dir = root(&id)?;
            let path = audio::asset(&dir, &asset, "source")?;
            let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
            let name = if let Some(data) = data {
                tmp.write_all(&B64.decode(data)?)?;
                String::new()
            } else {
                let Some(file) = app
                    .dialog()
                    .file()
                    .add_filter(
                        "Audio",
                        &["wav", "mp3", "ogg", "webm", "m4a", "flac", "mp4", "opus"],
                    )
                    .blocking_pick_file()
                else {
                    return Ok(Value::Null);
                };
                let source = file.into_path()?;
                std::io::copy(&mut fs::File::open(&source)?, &mut tmp)?;
                source
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            };
            tmp.persist_noclobber(&path)?;
            let length = audio::decode(&dir, &asset).inspect_err(|_| {
                let _ = fs::remove_file(&path);
            })?;
            return Ok(json!({"name":name,"length":length}));
        }
        Task::Decode { id, asset } => return Ok(json!(audio::decode(&root(&id)?, &asset)?)),
        Task::Render { id, clips } => return Ok(json!(audio::render(&root(&id)?, clips)?)),
        Task::Export {
            id,
            from,
            to,
            mp3,
            quality,
        } => {
            let ext = if mp3 { "mp3" } else { "wav" };
            let Some(file) = app
                .dialog()
                .file()
                .add_filter(ext, &[ext])
                .set_file_name(format!("iNote.{ext}"))
                .blocking_save_file()
            else {
                return Ok(json!(false));
            };
            let dest = file.into_path()?;
            let mut tmp = tempfile::NamedTempFile::new_in(dest.parent().context("invalidPath")?)?;
            audio::export(&root(&id)?, tmp.as_file_mut(), from, to, mp3, quality)?;
            store(app, p, |_| Ok(()))?;
            tmp.persist(dest)?;
            return Ok(json!(true));
        }
    }
    Ok(Value::Null)
}
