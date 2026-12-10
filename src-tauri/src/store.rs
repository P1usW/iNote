use crate::{archive, files};
use anyhow::{bail, ensure, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    theme: String,
    language: String,
    fullscreen: bool,
    remember: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "light".into(),
            language: "ru".into(),
            fullscreen: false,
            remember: false,
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Request {
    Bootstrap,
    Login {
        login: String,
    },
    Logout,
    DeleteProfile {
        id: String,
    },
    Settings {
        settings: Settings,
    },
    List,
    CreateFolder {
        name: String,
    },
    RenameFolder {
        name: String,
        to: String,
    },
    DeleteFolder {
        name: String,
    },
    CreateDocument {
        folder: String,
        name: String,
    },
    Read {
        folder: String,
        name: String,
    },
    Save {
        folder: String,
        name: String,
        content: String,
    },
    RenameDocument {
        folder: String,
        name: String,
        to: String,
    },
    DeleteDocument {
        folder: String,
        name: String,
    },
    Clear,
    ImportZip,
    ExportZip,
}

pub struct Store {
    db: Connection,
    directory: PathBuf,
    active: Option<String>,
}

impl Store {
    pub fn open(path: PathBuf) -> Result<Self> {
        let directory = path.join("profiles");
        fs::create_dir_all(&directory)?;
        files::checked(&directory)?;

        let db = Connection::open(path.join("inote.sqlite3"))?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON;

             CREATE TABLE IF NOT EXISTS profiles (
                 id TEXT PRIMARY KEY,
                 login TEXT NOT NULL,
                 normalized TEXT NOT NULL UNIQUE
             );

             CREATE TABLE IF NOT EXISTS config (
                 id INTEGER PRIMARY KEY CHECK(id=1),
                 settings TEXT NOT NULL,
                 remembered TEXT REFERENCES profiles(id) ON DELETE SET NULL
             );",
        )?;
        db.execute(
            "INSERT OR IGNORE INTO config VALUES(1,?1,NULL)",
            [serde_json::to_string(&Settings::default())?],
        )?;

        let active = db.query_row("SELECT remembered FROM config WHERE id=1", [], |r| r.get(0))?;
        let store = Self {
            db,
            directory,
            active,
        };

        for entry in fs::read_dir(&store.directory)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();

            if name.starts_with(".inote-stage-") {
                files::checked(&entry.path())?;
                fs::remove_dir_all(entry.path())?;
                continue;
            }

            if let Some(id) = name.strip_prefix(".backup-") {
                Uuid::parse_str(id)?;
                let root = store.directory.join(id);
                let exists: bool = store.db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM profiles WHERE id=?)",
                    [id],
                    |r| r.get(0),
                )?;

                if exists && !root.try_exists()? {
                    fs::rename(entry.path(), root)?;
                } else {
                    fs::remove_dir_all(entry.path())?;
                }
            }
        }

        Ok(store)
    }

    fn settings(&self) -> Result<Settings> {
        let raw: String = self
            .db
            .query_row("SELECT settings FROM config", [], |r| r.get(0))?;
        Ok(serde_json::from_str(&raw)?)
    }

    fn snapshot(&self) -> Result<Value> {
        let mut stmt = self
            .db
            .prepare("SELECT id,login FROM profiles ORDER BY normalized")?;
        let rows = stmt.query_map([], |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "login": row.get::<_, String>(1)?,
            }))
        })?;

        Ok(json!({
            "profiles": rows.collect::<rusqlite::Result<Vec<_>>>()?,
            "active": self.active,
            "settings": self.settings()?,
        }))
    }

    pub fn run(
        &mut self,
        expected: Option<&str>,
        req: Request,
        zip: Option<&Path>,
    ) -> Result<Value> {
        ensure!(
            matches!(req, Request::Bootstrap) || self.active.as_deref() == expected,
            "sessionChanged"
        );

        match req {
            Request::Bootstrap => self.snapshot(),
            Request::Login { login } => {
                ensure!(self.active.is_none(), "sessionChanged");
                let login = login.trim();
                ensure!(
                    !login.is_empty()
                        && login.chars().count() <= 80
                        && !login.chars().any(char::is_control),
                    "invalidLogin"
                );

                let normalized = login.to_lowercase();
                let remember = self.settings()?.remember;
                let tx = self.db.transaction()?;
                let known: Option<String> = tx
                    .query_row(
                        "SELECT id FROM profiles WHERE normalized=?",
                        [&normalized],
                        |r| r.get(0),
                    )
                    .optional()?;

                let id = known.unwrap_or_else(|| Uuid::new_v4().to_string());
                let root = self.directory.join(&id);
                fs::create_dir_all(&root)?;
                files::checked(&root)?;

                tx.execute(
                    "INSERT OR IGNORE INTO profiles VALUES(?,?,?)",
                    params![id, login, normalized],
                )?;
                tx.execute("UPDATE config SET remembered=?", [remember.then_some(&id)])?;
                tx.commit()?;

                self.active = Some(id);
                self.snapshot()
            }
            Request::Logout => {
                self.db.execute("UPDATE config SET remembered=NULL", [])?;
                self.active = None;
                self.snapshot()
            }
            Request::DeleteProfile { id } => {
                ensure!(self.active.is_none(), "sessionChanged");

                let known: String =
                    self.db
                        .query_row("SELECT id FROM profiles WHERE id=?", [id], |r| r.get(0))?;
                let root = self.directory.join(&known);
                let old = files::backup(&root);
                files::checked(&root)?;
                fs::rename(&root, &old)?;

                if let Err(e) = self.db.execute("DELETE FROM profiles WHERE id=?", [&known]) {
                    fs::rename(&old, root)?;
                    return Err(e.into());
                }

                fs::remove_dir_all(old)?;
                self.snapshot()
            }
            Request::Settings { settings } => {
                ensure!(
                    matches!(settings.theme.as_str(), "light" | "dark")
                        && matches!(settings.language.as_str(), "ru" | "en"),
                    "invalidSettings"
                );
                self.db.execute(
                    "UPDATE config SET settings=?, remembered=?",
                    params![
                        serde_json::to_string(&settings)?,
                        self.active.as_ref().filter(|_| settings.remember)
                    ],
                )?;
                self.snapshot()
            }
            request => {
                let root = self.directory.join(
                    self.active
                        .as_ref()
                        .ok_or_else(|| anyhow::anyhow!("sessionChanged"))?,
                );
                files::checked(&root)?;

                match request {
                    Request::List => return Ok(json!(files::tree(&root)?)),
                    Request::CreateFolder { name } => fs::create_dir(files::child(&root, &name)?)?,
                    Request::RenameFolder { name, to } => {
                        files::rename(&files::child(&root, &name)?, &files::child(&root, &to)?)?
                    }
                    Request::DeleteFolder { name } => {
                        fs::remove_dir_all(files::child(&root, &name)?)?
                    }
                    Request::Clear => files::replace(&root, files::stage(&root)?)?,
                    Request::ImportZip | Request::ExportZip => {
                        let path = zip.ok_or_else(|| anyhow::anyhow!("invalidPath"))?;
                        let parent = path
                            .parent()
                            .ok_or_else(|| anyhow::anyhow!("invalidPath"))?
                            .canonicalize()?;
                        ensure!(
                            !parent.starts_with(self.directory.parent().unwrap().canonicalize()?),
                            "invalidPath"
                        );

                        if matches!(request, Request::ImportZip) {
                            archive::import(&root, path)?;
                        } else {
                            archive::export(&root, path)?;
                        }

                        return Ok(json!(true));
                    }
                    Request::CreateDocument { folder, name } => {
                        let ext = files::suffix(&name)?;
                        let path = files::child(&files::child(&root, &folder)?, &name)?;
                        let initial = match ext {
                            files::BOARD => crate::board::initial(&self.settings()?.language),
                            files::DIAGRAM => files::EMPTY_GRAPH.to_owned(),
                            _ => String::new(),
                        };

                        files::write(&path, &initial, true)?;
                    }
                    Request::Read { folder, name } => {
                        let content = fs::read_to_string(files::child(
                            &files::child(&root, &folder)?,
                            &name,
                        )?)?;
                        files::validate_content(&name, &content)?;
                        return Ok(json!(content));
                    }
                    Request::Save {
                        folder,
                        name,
                        content,
                    } => {
                        files::validate_content(&name, &content)?;
                        files::write(
                            &files::child(&files::child(&root, &folder)?, &name)?,
                            &content,
                            false,
                        )?;
                    }
                    Request::RenameDocument { folder, name, to } => {
                        ensure!(
                            files::suffix(&name)? == files::suffix(&to)?,
                            "unknownFormat"
                        );
                        let dir = files::child(&root, &folder)?;
                        files::rename(&files::child(&dir, &name)?, &files::child(&dir, &to)?)?;
                    }
                    Request::DeleteDocument { folder, name } => {
                        files::suffix(&name)?;
                        fs::remove_file(files::child(&files::child(&root, &folder)?, &name)?)?;
                    }
                    _ => bail!("unknownOperation"),
                }
                Ok(Value::Null)
            }
        }
    }
}

#[cfg(test)]
mod tests;
