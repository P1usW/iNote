use crate::files;
use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::{
    cmp::Reverse,
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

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

    pub fn metadata(&self, folder: &str, name: &str) -> Result<(Option<i64>, bool)> {
        let known = self
            .db
            .prepare_cached(
                "SELECT created,pinned FROM items WHERE profile=? AND folder=? AND name=?",
            )?
            .query_row(params![self.profile, folder, name], |row| {
                Ok((row.get(0)?, row.get(1)?))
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
        Ok((created, false))
    }

    pub fn list(&self) -> Result<Vec<files::Folder>> {
        let mut folders = Vec::new();
        for mut folder in files::tree(self.root)? {
            let (created, pinned) = self.metadata(&folder.name, "")?;
            folder.pinned = pinned;
            let mut docs = Vec::with_capacity(folder.documents.len());
            for name in folder.documents {
                let (date, _) = self.metadata(&folder.name, &name)?;
                docs.push((Reverse(date), name.to_lowercase(), name));
            }

            docs.sort_unstable();
            folder.documents = docs.into_iter().map(|(_, _, name)| name).collect();
            folders.push((
                (
                    Reverse(pinned),
                    Reverse(created),
                    folder.name.to_lowercase(),
                ),
                folder,
            ));
        }

        folders.sort_unstable_by(|(a, x), (b, y)| a.cmp(b).then_with(|| x.name.cmp(&y.name)));
        Ok(folders.into_iter().map(|(_, folder)| folder).collect())
    }

    pub fn properties(&self, folder: &str, name: Option<&str>) -> Result<Value> {
        let path = files::item_path(self.root, folder, name)?;
        let (size, count) = if name.is_some() {
            (fs::metadata(&path)?.len(), 1)
        } else {
            let documents = files::folder(self.root, folder.to_owned())?.documents;
            let mut bytes = 0;
            for document in &documents {
                bytes += fs::metadata(path.join(document))?.len();
            }
            (bytes, documents.len())
        };
        let (created, _) = self.metadata(folder, name.unwrap_or(""))?;
        Ok(
            json!({ "name": name.unwrap_or(folder), "path": path, "size": size,
                   "fileCount": count, "createdAt": created }),
        )
    }

    pub fn forget_folder(&self, folder: &str) -> Result<()> {
        self.db.execute(
            "DELETE FROM items WHERE profile=? AND folder=?",
            params![self.profile, folder],
        )?;
        Ok(())
    }
}
