use anyhow::{bail, ensure, Result};
use serde_json::Value;
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::{NamedTempFile, TempDir};

pub const MARKDOWN: &str = ".md";
pub const SEQUENCE: &str = ".mmd";
pub const DIAGRAM: &str = ".inote.json";
pub const BOARD: &str = ".todo.json";
pub const PDF: &str = ".pdf.json";
pub const NOTEBOOK: &str = ".notebook.json";
pub const EMPTY_GRAPH: &str =
    r#"{"version":3,"nodes":[],"edges":[],"viewport":{"x":0,"y":0,"zoom":1}}"#;

pub struct Folder {
    pub path: String,
    pub documents: Vec<String>,
}

pub fn valid_name(name: &str) -> Result<()> {
    let device = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    ensure!(
        !name.is_empty()
            && name == name.trim()
            && !name.ends_with('.')
            && !name.starts_with('.')
            && name.encode_utf16().count() <= 240
            && !name
                .chars()
                .any(|c| c.is_control() || "<>:\"/\\|?*".contains(c))
            && !matches!(
                device.as_str(),
                "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
            )
            && !["COM", "LPT"]
                .iter()
                .any(|prefix| device
                    .strip_prefix(prefix)
                    .is_some_and(|n| n.chars().count() == 1 && "123456789¹²³".contains(n))),
        "invalidName"
    );
    Ok(())
}

pub fn suffix(name: &str) -> Result<&'static str> {
    valid_name(name)?;
    [
        DIAGRAM,
        BOARD,
        MARKDOWN,
        SEQUENCE,
        PDF,
        NOTEBOOK,
        ".table.json",
        ".mind.json",
        ".canvas.json",
        ".gantt.json",
        ".erd.json",
        ".slides.json",
    ]
    .into_iter()
    .find(|s| name.ends_with(s) && name.len() > s.len())
    .ok_or_else(|| anyhow::anyhow!("unknownFormat"))
}

pub fn checked(path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    ensure!(!metadata.file_type().is_symlink(), "invalidPath");
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(metadata.file_attributes() & 0x400 == 0, "invalidPath");
    }
    Ok(())
}

pub fn child(dir: &Path, name: &str) -> Result<PathBuf> {
    valid_name(name)?;
    checked(dir)?;

    let path = dir.join(name);
    match fs::symlink_metadata(&path) {
        Ok(_) => checked(&path)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }

    Ok(path)
}

pub fn directory(root: &Path, folder: Option<&str>) -> Result<PathBuf> {
    let mut dir = root.to_path_buf();
    checked(&dir)?;

    if let Some(folder) = folder {
        for component in folder.split('/') {
            dir = child(&dir, component)?;
            ensure!(dir.is_dir(), "invalidPath");
        }
    }

    Ok(dir)
}

pub fn parent(folder: &str) -> Option<&str> {
    folder.rsplit_once('/').map(|(parent, _)| parent)
}

pub fn basename(folder: &str) -> &str {
    folder.rsplit('/').next().unwrap()
}

pub fn joined(parent: Option<&str>, name: &str) -> String {
    match parent {
        Some(parent) => format!("{parent}/{name}"),
        None => name.to_owned(),
    }
}

pub fn item_path(root: &Path, folder: &str, name: Option<&str>) -> Result<PathBuf> {
    let dir = directory(root, Some(folder))?;

    if let Some(name) = name {
        suffix(name)?;
        let path = child(&dir, name)?;
        ensure!(path.is_file(), "missingFile");
        return Ok(path);
    }

    Ok(dir)
}

// A missing start denotes the profile root, which cannot contain documents.
pub fn tree(root: &Path, start: Option<&str>) -> Result<Vec<Folder>> {
    let mut pending = vec![(directory(root, start)?, start.map(str::to_owned))];
    let mut list = Vec::new();

    while let Some((dir, path)) = pending.pop() {
        let mut documents = Vec::new();

        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let kind = entry.file_type()?;

            if name.starts_with('.') {
                continue;
            }

            if kind.is_dir() {
                valid_name(&name)?;
                checked(&entry.path())?;
                pending.push((entry.path(), Some(joined(path.as_deref(), &name))));
            } else if path.is_some() && kind.is_file() && suffix(&name).is_ok() {
                checked(&entry.path())?;
                documents.push(name);
            }
        }

        if let Some(path) = path {
            list.push(Folder { path, documents });
        }
    }

    Ok(list)
}

fn valid_text_style(style: &Value) -> bool {
    matches!(
        style["font"].as_str(),
        Some("Inter" | "Arial" | "Verdana" | "Georgia" | "Times New Roman" | "Courier New")
    ) && matches!(style["size"].as_str(), Some("S" | "M" | "L" | "XL"))
        && matches!(style["align"].as_str(), Some("left" | "center" | "right"))
        && style.get("color").is_none_or(|value| {
            value
                .as_str()
                .and_then(|color| color.strip_prefix('#'))
                .is_some_and(|rgb| rgb.len() == 6 && rgb.bytes().all(|b| b.is_ascii_hexdigit()))
        })
}

pub fn validate_content(name: &str, content: &str) -> Result<()> {
    match suffix(name)? {
        MARKDOWN | SEQUENCE => return Ok(()),
        BOARD => return crate::board::validate(content),
        DIAGRAM => {}
        ext => return crate::documents::validate(ext, content),
    }

    let valid = || -> Option<()> {
        let graph: Value = serde_json::from_str(content).ok()?;
        let version = graph["version"].as_u64()?;
        if !matches!(version, 1..=3) {
            return None;
        }

        let mut ids = HashSet::new();
        let mut endpoints = HashSet::new();
        let mut groups = HashSet::new();
        let mut referenced_groups = HashSet::new();

        for n in graph["nodes"].as_array()? {
            let id = n["id"].as_str()?;
            let kind = n["kind"].as_str()?;

            if id.is_empty() || !ids.insert(id) {
                return None;
            }

            match kind {
                "service" | "database" | "queue" => {
                    endpoints.insert(id);
                }
                "actor" | "client" | "externalService" | "worker" | "scheduler" | "apiGateway"
                | "loadBalancer" | "cdn" | "dns" | "firewall" | "cache" | "objectStorage"
                | "condition"
                    if version >= 2 =>
                {
                    endpoints.insert(id);
                }
                "rectangle" | "circle" | "triangle" | "decision" | "terminator" | "inputOutput"
                | "routerNode" | "switchNode" | "wifi" | "cloudNode" | "containerNode"
                | "region" | "proxy" | "eventBus" | "microservice" | "desktop" | "mobile"
                | "browser" | "imageNode"
                    if version == 3 =>
                {
                    endpoints.insert(id);
                    if kind == "imageNode"
                        && (!crate::documents::image(n["src"].as_str()?)
                            || !n["width"]
                                .as_f64()
                                .is_some_and(|x| (32.0..=2000.0).contains(&x)))
                    {
                        return None;
                    }
                }
                "group" if version >= 2 && n.get("groupId").is_none() => {
                    groups.insert(id);
                }
                "text" if version >= 2 => {}
                _ => return None,
            }

            if version >= 2 {
                if n.get("link").is_some_and(|v| !v.is_string()) {
                    return None;
                }
                if let Some(group) = n.get("groupId") {
                    referenced_groups.insert(group.as_str()?);
                }

                if let Some(style) = n.get("textStyle") {
                    if kind != "text" || !valid_text_style(style) {
                        return None;
                    }
                }
            }

            n["label"].as_str()?;
            n["x"].as_f64()?;
            n["y"].as_f64()?;
        }

        if referenced_groups != groups {
            return None;
        }

        let mut edges = HashSet::new();
        for e in graph["edges"].as_array()? {
            if !edges.insert(e["id"].as_str()?)
                || !endpoints.contains(e["source"].as_str()?)
                || !endpoints.contains(e["target"].as_str()?)
            {
                return None;
            }

            if version >= 2 {
                e["label"].as_str()?;
                e["dashed"].as_bool()?;
                e["bidirectional"].as_bool()?;
            }
        }

        let view = &graph["viewport"];
        view["x"].as_f64()?;
        view["y"].as_f64()?;
        (view["zoom"].as_f64()? > 0.0).then_some(())
    };

    ensure!(valid().is_some(), "invalidDiagram");
    Ok(())
}

pub fn write(path: &Path, text: &str, create: bool) -> Result<()> {
    let mut temp = NamedTempFile::new_in(path.parent().unwrap())?;
    temp.write_all(text.as_bytes())?;
    temp.as_file().sync_all()?;

    if create {
        temp.persist_noclobber(path).map_err(|e| e.error)?;
    } else {
        ensure!(path.is_file(), "missingFile");
        temp.persist(path)?;
    }
    Ok(())
}

pub fn rename(from: &Path, to: &Path) -> Result<()> {
    if from == to {
        return Ok(());
    }

    ensure!(!to.try_exists()?, "alreadyExists");
    fs::rename(from, to)?;
    Ok(())
}

pub fn backup(root: &Path) -> PathBuf {
    root.with_file_name(format!(
        ".backup-{}",
        root.file_name().unwrap().to_string_lossy()
    ))
}

pub fn stage(root: &Path) -> Result<TempDir> {
    Ok(tempfile::Builder::new()
        .prefix(".inote-stage-")
        .tempdir_in(root.parent().unwrap())?)
}

// A directory rename publishes all imported files together. Startup restores
// the previous tree if the process exited between the two renames.
pub fn replace(root: &Path, staged: TempDir) -> Result<()> {
    checked(root)?;
    let old = backup(root);
    ensure!(!old.try_exists()?, "pendingCleanup");

    fs::rename(root, &old)?;
    if let Err(e) = fs::rename(staged.path(), root) {
        fs::rename(&old, root)?;
        bail!(e);
    }

    fs::remove_dir_all(old)?;
    Ok(())
}
