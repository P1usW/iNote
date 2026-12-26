use crate::{files, store::catalog::Catalog};
use anyhow::{ensure, Result};
use std::collections::HashMap;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};
use tempfile::NamedTempFile;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

pub fn export(catalog: &Catalog<'_>, path: &Path) -> Result<()> {
    let temp = write_zip(catalog, None, path.parent().unwrap())?;
    temp.persist(path)?;
    Ok(())
}

pub fn export_folder(catalog: &Catalog<'_>, name: String, downloads: &Path) -> Result<String> {
    let mut temp = write_zip(catalog, Some(&name), downloads)?;
    let name = files::basename(&name);
    let mut index = 1;
    loop {
        let filename = if index == 1 {
            format!("{name}.zip")
        } else {
            format!("{name} ({index}).zip")
        };
        match temp.persist_noclobber(downloads.join(&filename)) {
            Ok(_) => return Ok(filename),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
                temp = e.file;
                index += 1;
            }
            Err(e) => return Err(e.error.into()),
        }
    }
}

fn linked(name: &str) -> bool {
    name.ends_with(files::DIAGRAM) || name.ends_with(".canvas.json")
}

// Portable references are paths inside this archive only. Never resolve them on disk.
fn rewrite(content: &str, refs: &HashMap<String, String>) -> Result<String> {
    if !content.contains("\"link\"") {
        return Ok(content.to_owned());
    }
    let mut value: serde_json::Value = serde_json::from_str(content)?;
    for key in ["nodes", "objects"] {
        if let Some(nodes) = value.get_mut(key).and_then(serde_json::Value::as_array_mut) {
            for n in nodes {
                if let Some(link) = n["link"].as_str().filter(|s| !s.is_empty()) {
                    n["link"] = serde_json::Value::String(
                        refs.get(link).cloned().unwrap_or_else(|| "missing".into()),
                    );
                }
            }
        }
    }
    Ok(value.to_string())
}

fn write_zip(
    catalog: &Catalog<'_>,
    start: Option<&str>,
    destination: &Path,
) -> Result<NamedTempFile> {
    let root = catalog.root;
    let mut temp = NamedTempFile::new_in(destination)?;

    {
        let mut zip = ZipWriter::new(temp.as_file_mut());
        let opts = SimpleFileOptions::default();

        let offset = start.and_then(files::parent).map_or(0, |p| p.len() + 1);

        let tree = files::tree(root, start)?;
        let mut refs = HashMap::new();
        for folder in &tree {
            for name in &folder.documents {
                catalog.metadata(&folder.path, name)?;
                refs.insert(
                    catalog.identity(&folder.path, name)?.0,
                    format!("zip:{}/{}", &folder.path[offset..], name),
                );
            }
        }
        for folder in tree {
            let relative = &folder.path[offset..];
            zip.add_directory(format!("{relative}/"), opts)?;
            for name in folder.documents {
                zip.start_file(format!("{relative}/{name}"), opts)?;
                if linked(&name) {
                    let text = fs::read_to_string(root.join(&folder.path).join(&name))?;
                    zip.write_all(rewrite(&text, &refs)?.as_bytes())?;
                    continue;
                }
                std::io::copy(
                    &mut fs::File::open(root.join(&folder.path).join(name))?,
                    &mut zip,
                )?;
            }
        }

        zip.finish()?;
    }

    temp.as_file().sync_all()?;
    Ok(temp)
}

pub fn import(catalog: &Catalog<'_>, path: &Path) -> Result<()> {
    let root = catalog.root;
    let mut refs = HashMap::new();
    let mut pending = Vec::new();
    let mut zip = ZipArchive::new(fs::File::open(path)?)?;
    ensure!(zip.len() <= 20000, "archiveSize");

    let staged = files::stage(root)?;
    // Preserve everything already present, including files created outside the app.
    copy_tree(root, staged.path())?;

    let mut remaining = 512 * 1024 * 1024u64;
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        ensure!(
            !entry.is_symlink() && entry.enclosed_name().is_some(),
            "invalidArchive"
        );

        let raw = entry.name().to_owned();
        ensure!(!raw.contains("//") && !raw.contains('\\'), "invalidArchive");
        let (folders, document) = if entry.is_dir() {
            (raw.trim_end_matches('/'), None)
        } else {
            let (folders, name) = raw
                .rsplit_once('/')
                .ok_or_else(|| anyhow::anyhow!("invalidArchive"))?;
            (folders, Some(name.to_owned()))
        };

        let mut dir = staged.path().to_path_buf();
        for part in folders.split('/') {
            dir = files::child(&dir, part)?;
            if !dir.try_exists()? {
                fs::create_dir(&dir)?;
            }
            ensure!(dir.is_dir(), "invalidArchive");
        }

        let Some(name) = document else {
            continue;
        };
        let ext = files::suffix(&name)?;
        ensure!(entry.size() <= remaining, "archiveSize");

        let mut content = String::new();
        entry.take(remaining + 1).read_to_string(&mut content)?;
        remaining = remaining
            .checked_sub(content.len() as u64)
            .ok_or_else(|| anyhow::anyhow!("archiveSize"))?;
        files::validate_content(&name, &content)?;

        let base = name.strip_suffix(ext).unwrap();
        let mut output = files::child(&dir, &name)?;
        let mut index = 2;
        while output.try_exists()? {
            output = files::child(&dir, &format!("{base} ({index}){ext}"))?;
            index += 1;
        }

        let target = output.file_name().unwrap().to_str().unwrap();
        catalog.record_new(folders, target)?;
        refs.insert(
            format!("zip:{folders}/{name}"),
            catalog.identity(folders, target)?.0,
        );
        if linked(&name) {
            pending.push(output.clone());
        }
        let mut out = fs::File::create_new(output)?;
        out.write_all(content.as_bytes())?;
        out.sync_all()?;
    }

    for path in pending {
        let text = rewrite(&fs::read_to_string(&path)?, &refs)?;
        files::write(&path, &text, false)?;
    }
    files::replace(root, staged)
}

pub(crate) fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        files::checked(&entry.path())?;
        let dest = to.join(entry.file_name());

        if entry.file_type()?.is_dir() {
            fs::create_dir(&dest)?;
            copy_tree(&entry.path(), &dest)?;
        } else {
            ensure!(entry.file_type()?.is_file(), "invalidPath");
            // Files in staging are only ever created, never overwritten.
            if fs::hard_link(entry.path(), &dest).is_err() {
                fs::copy(entry.path(), dest)?;
            }
        }
    }
    Ok(())
}
