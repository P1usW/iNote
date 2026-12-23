use crate::files;
use anyhow::{ensure, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    cmp::Reverse,
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum View {
    Huge,
    Large,
    Medium,
    Small,
    List,
    #[default]
    Table,
    Tiles,
    Content,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Sort {
    #[default]
    Date,
    Name,
}

#[derive(Default, Deserialize, Serialize)]
pub struct Preferences {
    view: View,
    sort: Sort,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    uid: String,
    name: String,
    path: String,
    created_at: Option<i64>,
    pinned: bool,
    preferences: Preferences,
    documents: Vec<Document>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    uid: String,
    opened_at: Option<i64>,
    name: String,
    created_at: Option<i64>,
    size: u64,
}

pub struct Metadata {
    created: Option<i64>,
    pinned: bool,
    preferences: Option<String>,
}

// An empty document name identifies the folder itself. Disk determines membership;
// SQLite preserves logical creation times when an atomic save replaces a file.
pub struct Catalog<'a> {
    pub db: &'a Connection,
    pub profile: &'a str,
    pub root: &'a Path,
}

fn millis(time: SystemTime) -> Option<i64> {
    match time.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_millis()).ok(),
        Err(e) => i64::try_from(e.duration().as_millis()).ok().map(|t| -t),
    }
}

impl Catalog<'_> {
    pub fn record_new(&self, folder: &str, name: &str) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO items(profile,folder,name,created) VALUES(?,?,?,?)",
            params![self.profile, folder, name, millis(SystemTime::now())],
        )?;
        Ok(())
    }

    pub fn metadata(&self, folder: &str, name: &str) -> Result<Metadata> {
        let known = self
            .db
            .prepare_cached(
                "SELECT created,pinned,preferences FROM items WHERE profile=? AND folder=? AND name=?",
            )?
            .query_row(params![self.profile, folder, name], |row| {
                Ok(Metadata {created: row.get(0)?, pinned: row.get(1)?, preferences: row.get(2)?})
            })
            .optional()?;

        if let Some(value) = known {
            return Ok(value);
        }

        let path = self.root.join(folder).join(name);
        let created = fs::metadata(path)?.created().ok().and_then(millis);
        self.db
            .prepare_cached("INSERT INTO items(profile,folder,name,created) VALUES(?,?,?,?)")?
            .execute(params![self.profile, folder, name, created])?;
        Ok(Metadata {
            created,
            pinned: false,
            preferences: None,
        })
    }

    pub fn identity(&self, folder: &str, name: &str) -> Result<(String, Option<i64>)> {
        Ok(self
            .db
            .prepare_cached("SELECT uid,opened FROM items WHERE profile=? AND folder=? AND name=?")?
            .query_row(params![self.profile, folder, name], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?)
    }
    pub fn list(&self) -> Result<Vec<Folder>> {
        let mut folders = Vec::new();

        for folder in files::tree(self.root, None)? {
            let path = folder.path;
            let metadata = self.metadata(&path, "")?;
            let preferences = metadata
                .preferences
                .as_deref()
                .map(serde_json::from_str)
                .transpose()?
                .unwrap_or_default();
            let mut documents = Vec::with_capacity(folder.documents.len());

            for name in folder.documents {
                let created_at = self.metadata(&path, &name)?.created;
                let size = fs::metadata(self.root.join(&path).join(&name))?.len();
                let (uid, opened_at) = self.identity(&path, &name)?;
                documents.push(Document {
                    uid,
                    opened_at,
                    name,
                    created_at,
                    size,
                });
            }

            documents.sort_by_cached_key(|doc| {
                (
                    Reverse(doc.created_at),
                    doc.name.to_lowercase(),
                    doc.name.clone(),
                )
            });
            folders.push(Folder {
                uid: self.identity(&path, "")?.0,
                name: files::basename(&path).to_owned(),
                path,
                created_at: metadata.created,
                pinned: metadata.pinned,
                preferences,
                documents,
            });
        }

        folders.sort_by_cached_key(|folder| {
            (
                Reverse(folder.pinned),
                Reverse(folder.created_at),
                folder.path.to_lowercase(),
                folder.path.clone(),
            )
        });
        Ok(folders)
    }

    pub fn properties(&self, folder: &str, name: Option<&str>) -> Result<Value> {
        let path = files::item_path(self.root, folder, name)?;
        let (size, count) = if name.is_some() {
            (fs::metadata(&path)?.len(), 1)
        } else {
            let mut bytes = 0;
            let mut count = 0;

            for nested in files::tree(self.root, Some(folder))? {
                let dir = self.root.join(nested.path);
                count += nested.documents.len();
                for document in nested.documents {
                    bytes += fs::metadata(dir.join(document))?.len();
                }
            }

            (bytes, count)
        };
        let created = self.metadata(folder, name.unwrap_or(""))?.created;
        Ok(
            json!({ "name": name.unwrap_or_else(|| files::basename(folder)), "path": path, "size": size,
                   "fileCount": count, "createdAt": created }),
        )
    }

    pub fn relocate_folder(&self, folder: &str, parent: Option<&str>, name: &str) -> Result<()> {
        let from = files::directory(self.root, Some(folder))?;
        let dir = files::directory(self.root, parent)?;
        let to = files::child(&dir, name)?;
        let target = files::joined(parent, name);

        if folder == target {
            return Ok(());
        }

        ensure!(
            !dir.canonicalize()?.starts_with(from.canonicalize()?),
            "invalidPath"
        );
        ensure!(!to.try_exists()?, "alreadyExists");
        self.forget_folder(&target)?;
        self.db.execute(
            "UPDATE items SET folder=?3||substr(folder,length(?2)+1)
             WHERE profile=?1 AND (folder=?2 OR substr(folder,1,length(?2)+1)=?2||'/')",
            params![self.profile, folder, target],
        )?;

        files::rename(&from, &to)
    }

    pub fn relocate_document(
        &self,
        folder: &str,
        name: &str,
        target: &str,
        to: &str,
    ) -> Result<()> {
        ensure!(files::suffix(name)? == files::suffix(to)?, "unknownFormat");
        let from = files::item_path(self.root, folder, Some(name))?;
        let dest = files::child(&files::directory(self.root, Some(target))?, to)?;

        if folder == target && name == to {
            return Ok(());
        }

        ensure!(!dest.try_exists()?, "alreadyExists");
        self.db.execute(
            "DELETE FROM items WHERE profile=? AND folder=? AND name=?",
            params![self.profile, target, to],
        )?;
        self.db.execute(
            "UPDATE items SET folder=?, name=? WHERE profile=? AND folder=? AND name=?",
            params![target, to, self.profile, folder, name],
        )?;

        files::rename(&from, &dest)
    }

    pub fn forget_folder(&self, folder: &str) -> Result<()> {
        self.db.execute(
            "DELETE FROM items WHERE profile=?1 AND (folder=?2 OR substr(folder,1,length(?2)+1)=?2||'/')",
            params![self.profile, folder],
        )?;
        Ok(())
    }
}
