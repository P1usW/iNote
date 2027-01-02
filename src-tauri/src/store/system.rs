use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS local_state(
        profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        kind TEXT NOT NULL, data TEXT NOT NULL, PRIMARY KEY(profile,kind));
    CREATE TABLE IF NOT EXISTS inbox(
        profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        id TEXT NOT NULL, body TEXT NOT NULL, created INTEGER NOT NULL, PRIMARY KEY(profile,id));
    CREATE TABLE IF NOT EXISTS trash(
        profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        id TEXT NOT NULL, path TEXT NOT NULL, document INTEGER NOT NULL, removed INTEGER NOT NULL,
        size INTEGER NOT NULL, metadata TEXT NOT NULL, PRIMARY KEY(profile,id));
    CREATE TABLE IF NOT EXISTS file_operation(
        id INTEGER PRIMARY KEY CHECK(id=1), stage TEXT NOT NULL, moves TEXT NOT NULL, committed INTEGER NOT NULL);
    ")?;
    media::init(db)?;
    search::init(db)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Note {
    id: String,
    text: String,
    created: i64,
}

fn now() -> Result<i64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as i64)
}

fn uuid(id: &str) -> Result<()> {
    ensure!(Uuid::parse_str(id)?.to_string() == id, "invalidPath");
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Entry {
    folder: String,
    name: String,
    uid: String,
    created: Option<i64>,
    opened: Option<i64>,
    pinned: bool,
    preferences: Option<String>,
}

impl Store {
    fn catalog(&self) -> Result<(&str, PathBuf)> {
        let id = self.active_profile()?;
        let root = self.directory.join(id);
        files::checked(&root)?;
        Ok((id, root))
    }

    fn bin(&self, profile: &str) -> Result<PathBuf> {
        uuid(profile)?;
        let base = self.directory.parent().unwrap().join("trash");
        fs::create_dir_all(&base)?;
        files::checked(&base)?;
        let dir = base.join(profile);
        fs::create_dir_all(&dir)?;
        files::checked(&dir)?;
        Ok(dir)
    }

    // Only application-created relative paths are recorded. Recovery runs under
    // workspace.lock in both the desktop process and the standalone MCP server.
    pub(super) fn recover_system(&self) -> Result<()> {
        let Some((stage, moves, committed)) = self
            .db
            .query_row(
                "SELECT stage,moves,committed FROM file_operation",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, bool>(2)?,
                    ))
                },
            )
            .optional()?
        else {
            return Ok(());
        };
        ensure!(
            stage.starts_with(".inote-stage-") && !stage.contains(['\\', '/']),
            "invalidPath"
        );
        let base = self.directory.parent().unwrap();
        let dir = self.directory.join(&stage);
        let resolve = |relative: PathBuf| -> Result<PathBuf> {
            ensure!(
                relative.starts_with("profiles")
                    || relative.starts_with("trash")
                    || relative.starts_with("media"),
                "invalidPath"
            );
            let mut path = base.to_owned();
            for component in relative.components() {
                ensure!(
                    matches!(component, std::path::Component::Normal(_)),
                    "invalidPath"
                );
                path.push(component);
                if path.try_exists()? {
                    files::checked(&path)?;
                }
            }
            Ok(path)
        };
        if !committed {
            let steps: Vec<(PathBuf, PathBuf)> = serde_json::from_str(&moves)?;
            for (from, to) in steps.into_iter().rev() {
                let from = resolve(from)?;
                let to = resolve(to)?;
                if !from.try_exists()? && to.try_exists()? {
                    files::rename(&to, &from)?;
                }
            }
        }
        // Keep the journal until cleanup succeeds. Never replay a rollback
        // after removing its staged inputs.
        self.db
            .execute("UPDATE file_operation SET committed=1", [])?;
        if dir.try_exists()? {
            files::checked(&dir)?;
            fs::remove_dir_all(dir)?;
        }
        self.db.execute("DELETE FROM file_operation", [])?;
        Ok(())
    }

    pub(super) fn publish(
        &self,
        stage: tempfile::TempDir,
        moves: Vec<(PathBuf, PathBuf)>,
        apply: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let base = self.directory.parent().unwrap();
        let steps = moves
            .iter()
            .map(|(a, b)| Ok((a.strip_prefix(base)?, b.strip_prefix(base)?)))
            .collect::<Result<Vec<_>>>()?;
        let name = stage.path().file_name().unwrap().to_string_lossy();
        self.db.execute(
            "INSERT INTO file_operation VALUES(1,?,?,0)",
            params![name, serde_json::to_string(&steps)?],
        )?;
        let _dir = stage.keep();
        let result = (|| -> Result<()> {
            let tx = self.db.unchecked_transaction()?;
            apply()?;
            for (from, to) in moves {
                files::checked(&from)?;
                files::rename(&from, &to)?;
            }
            tx.execute("UPDATE file_operation SET committed=1", [])?;
            tx.commit()?;
            Ok(())
        })();
        self.recover_system()?;
        result
    }

    pub(super) fn remove_tree(&self, id: &str, profile: bool) -> Result<()> {
        let root = self.directory.join(id);
        let bin = self.bin(id)?;
        let stage = files::stage(&root)?;
        let mut moves = vec![
            (root.clone(), stage.path().join("old")),
            (bin, stage.path().join("trash")),
        ];
        if profile {
            moves.push((self.media_parent(id)?, stage.path().join("media")));
        } else {
            let empty = stage.path().join("empty");
            fs::create_dir(&empty)?;
            moves.push((empty, root));
        }
        self.publish(stage, moves, || {
            if profile {
                self.db.execute("DELETE FROM profiles WHERE id=?", [id])?;
            } else {
                self.db.execute("DELETE FROM items WHERE profile=?", [id])?;
                self.db.execute("DELETE FROM trash WHERE profile=?", [id])?;
                self.db.execute(
                    "DELETE FROM local_state WHERE profile=? AND kind='layout'",
                    [id],
                )?;
            }
            Ok(())
        })
    }

    pub(super) fn clear_files(&self) -> Result<Value> {
        self.remove_tree(self.active_profile()?, false)?;
        Ok(Value::Null)
    }

    pub(super) fn local_state_value(&self, key: &str) -> Result<Value> {
        let row = self
            .db
            .query_row(
                "SELECT data FROM local_state WHERE profile=? AND kind=?",
                params![self.active_profile()?, key],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        Ok(serde_json::from_str(row.as_deref().unwrap_or("null"))?)
    }

    pub(super) fn save_local(&self, key: &str, data: Value) -> Result<Value> {
        let p = self.active_profile()?;
        ensure!(
            matches!(key, "layout" | "preferences" | "widgets") && data.is_object(),
            "invalidSettings"
        );
        if key == "preferences" {
            ensure!(
                data["days"]
                    .as_u64()
                    .is_some_and(|days| (1..=3650).contains(&days))
                    && ["contacts", "calendar", "diary"]
                        .iter()
                        .all(|k| data[k].is_boolean()),
                "invalidSettings"
            );
        }
        let tx = self.db.unchecked_transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO local_state VALUES(?,?,?)",
            params![p, key, data.to_string()],
        )?;
        if key == "preferences" {
            search::reset_personal(&tx, p)?;
        }
        tx.commit()?;
        Ok(Value::Null)
    }

    pub(super) fn discard(&self, folder: &str, name: Option<&str>) -> Result<Value> {
        let (p, root) = self.catalog()?;
        let path = files::item_path(&root, folder, name)?;
        let catalog = Catalog {
            db: &self.db,
            profile: p,
            root: &root,
        };
        let size = catalog.properties(folder, name)?["size"].as_u64().unwrap();
        if name.is_none() {
            for branch in files::tree(&root, Some(folder))? {
                catalog.metadata(&branch.path, "")?;
                for file in branch.documents {
                    catalog.metadata(&branch.path, &file)?;
                }
            }
        }
        let mut stmt = self.db.prepare(
            "SELECT folder,name,uid,created,opened,pinned,preferences FROM items
        WHERE profile=?1 AND ((?3 IS NOT NULL AND folder=?2 AND name=?3) OR
        (?3 IS NULL AND (folder=?2 OR substr(folder,1,length(?2)+1)=?2||'/')))",
        )?;
        let entries = stmt
            .query_map(params![p, folder, name], |r| {
                Ok(Entry {
                    folder: r.get(0)?,
                    name: r.get(1)?,
                    uid: r.get(2)?,
                    created: r.get(3)?,
                    opened: r.get(4)?,
                    pinned: r.get(5)?,
                    preferences: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let id = Uuid::new_v4().to_string();
        let relative = name.map_or_else(|| folder.to_owned(), |n| format!("{folder}/{n}"));
        self.publish(
            files::stage(&root)?,
            vec![(path, self.bin(p)?.join(&id))],
            || {
                self.db.execute(
                    "INSERT INTO trash VALUES(?,?,?,?,?,?,?)",
                    params![
                        p,
                        id,
                        relative,
                        name.is_some(),
                        now()?,
                        size,
                        serde_json::to_string(&entries)?
                    ],
                )?;
                if let Some(n) = name {
                    self.db.execute(
                        "DELETE FROM items WHERE profile=? AND folder=? AND name=?",
                        params![p, folder, n],
                    )?;
                } else {
                    catalog.forget_folder(folder)?;
                }
                Ok(())
            },
        )?;
        Ok(Value::Null)
    }

    fn retention(&self) -> Result<i64> {
        Ok(self.local_state_value("preferences")?["days"]
            .as_i64()
            .unwrap_or(30)
            * 86_400_000)
    }

    pub(super) fn trash(&self) -> Result<Value> {
        let duration = self.retention()?;
        let mut stmt = self.db.prepare(
            "SELECT id,path,document,removed,size FROM trash WHERE profile=? ORDER BY removed DESC",
        )?;
        let rows=stmt.query_map([self.active_profile()?],|r|{
            let removed=r.get::<_,i64>(3)?;
            Ok(json!({"id":r.get::<_,String>(0)?,"path":r.get::<_,String>(1)?,"document":r.get::<_,bool>(2)?,
                "removed":removed,"expires":removed+duration,"size":r.get::<_,u64>(4)?}))
        })?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!(rows))
    }

    pub(super) fn expire(&self) -> Result<Value> {
        let cutoff = now()? - self.retention()?;
        let mut stmt = self
            .db
            .prepare("SELECT id FROM trash WHERE profile=? AND removed<=?")?;
        let ids = stmt
            .query_map(params![self.active_profile()?, cutoff], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        self.purge(&ids)
    }

    pub(super) fn purge(&self, ids: &[String]) -> Result<Value> {
        let (p, root) = self.catalog()?;
        if ids.is_empty() {
            return Ok(Value::Null);
        }
        let stage = files::stage(&root)?;
        let bin = self.bin(p)?;
        let mut moves = vec![];
        for id in ids {
            uuid(id)?;
            moves.push((bin.join(id), stage.path().join(id)));
        }
        self.publish(stage, moves, || {
            for id in ids {
                ensure!(
                    self.db
                        .execute("DELETE FROM trash WHERE profile=? AND id=?", params![p, id])?
                        == 1,
                    "missingFile"
                );
            }
            Ok(())
        })?;
        Ok(Value::Null)
    }

    pub(super) fn restore_trash(
        &self,
        id: &str,
        destination: Option<String>,
        rename: bool,
    ) -> Result<Value> {
        uuid(id)?;
        let (p, root) = self.catalog()?;
        let (path, doc, metadata) = self.db.query_row(
            "SELECT path,document,metadata FROM trash WHERE profile=? AND id=?",
            params![p, id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, bool>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )?;
        let mut entries: Vec<Entry> = serde_json::from_str(&metadata)?;
        let parent = destination
            .as_deref()
            .unwrap_or_else(|| files::parent(&path).unwrap_or(""));
        ensure!(!doc || !parent.is_empty(), "invalidPath");
        let stage = files::stage(&root)?;
        let mut dir = root.clone();
        let mut moves = Vec::new();
        if !parent.is_empty() {
            for part in parent.split('/') {
                files::valid_name(part)?;
                if moves.is_empty() {
                    dir = files::child(&dir, part)?;
                    if dir.try_exists()? {
                        ensure!(dir.is_dir(), "invalidPath");
                        continue;
                    }
                } else {
                    dir.push(part);
                }
                ensure!(destination.is_none(), "invalidPath");
                let empty = stage.path().join(moves.len().to_string());
                fs::create_dir(&empty)?;
                moves.push((empty, dir.clone()));
            }
        }
        let name = files::basename(&path);
        files::valid_name(name)?;
        let ext = if doc { files::suffix(name)? } else { "" };
        let mut target = name.to_owned();
        let mut n = 0;
        while dir.join(&target).try_exists()? {
            ensure!(rename, "alreadyExists");
            n += 1;
            target = format!("{} ({n}){ext}", &name[..name.len() - ext.len()]);
            files::valid_name(&target)?;
        }
        let new_path = files::joined((!parent.is_empty()).then_some(parent), &target);
        let original = self.bin(p)?.join(id);
        files::checked(&original)?;
        // A profile snapshot can bring back the same UID while its earlier
        // revision is still in the local bin. Fork only those identities.
        let mut replacements = std::collections::HashMap::new();
        let mut exists = self
            .db
            .prepare("SELECT EXISTS(SELECT 1 FROM items WHERE profile=? AND uid=?)")?;
        for item in &mut entries {
            if !item.name.is_empty()
                && exists.query_row(params![p, item.uid], |r| r.get::<_, bool>(0))?
            {
                let uid = Uuid::new_v4().simple().to_string();
                replacements.insert(item.uid.clone(), uid.clone());
                item.uid = uid;
            }
        }
        if !doc && !replacements.is_empty() {
            let copy = stage.path().join("copy");
            fs::create_dir(&copy)?;
            archive::copy_tree(&original, &copy)?;
            for entry in &entries {
                if entry.name.ends_with(files::DIAGRAM) || entry.name.ends_with(".canvas.json") {
                    let suffix = entry
                        .folder
                        .strip_prefix(&path)
                        .ok_or_else(|| anyhow::anyhow!("invalidPath"))?
                        .trim_start_matches('/');
                    let subdir = files::directory(&copy, (!suffix.is_empty()).then_some(suffix))?;
                    let file = files::child(&subdir, &entry.name)?;
                    let mut data: Value = serde_json::from_str(&fs::read_to_string(&file)?)?;
                    for field in ["objects", "nodes"] {
                        for item in data
                            .get_mut(field)
                            .and_then(Value::as_array_mut)
                            .into_iter()
                            .flatten()
                        {
                            if let Some(uid) =
                                item["link"].as_str().and_then(|k| replacements.get(k))
                            {
                                item["link"] = json!(uid);
                            }
                        }
                    }
                    files::write(&file, &data.to_string(), false)?;
                }
            }
            moves.push((original, stage.path().join("old")));
            moves.push((copy, dir.join(&target)));
        } else {
            moves.push((original, dir.join(&target)));
        }
        self.publish(stage, moves, || {
            for e in entries {
                let (folder, file) = if doc {
                    (parent.to_owned(), target.clone())
                } else {
                    (
                        format!(
                            "{new_path}{}",
                            e.folder
                                .strip_prefix(&path)
                                .ok_or_else(|| anyhow::anyhow!("invalidPath"))?
                        ),
                        e.name,
                    )
                };
                // Folder grants refer to their old UID. A restored folder always gets a fresh one.
                let uid = if file.is_empty() { None } else { Some(e.uid) };
                self.db.execute(
                    "INSERT INTO items(profile,folder,name,uid,created,opened,pinned,preferences)
                    VALUES(?,?,?,?,?,?,?,?)",
                    params![
                        p,
                        folder,
                        file,
                        uid,
                        e.created,
                        e.opened,
                        e.pinned,
                        e.preferences
                    ],
                )?;
            }
            self.db
                .execute("DELETE FROM trash WHERE profile=? AND id=?", params![p, id])?;
            Ok(())
        })?;
        Ok(json!(new_path))
    }

    pub(super) fn inbox(&self) -> Result<Value> {
        let mut stmt = self.db.prepare(
            "SELECT id,body,created FROM inbox WHERE profile=? ORDER BY created DESC,rowid DESC",
        )?;
        let rows = stmt
            .query_map([self.active_profile()?], |r| {
                Ok(Note {
                    id: r.get(0)?,
                    text: r.get(1)?,
                    created: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!(rows))
    }

    pub(super) fn insert_note(&self, n: &Note) -> Result<()> {
        uuid(&n.id)?;
        ensure!(
            !n.text.trim().is_empty() && n.created > 0,
            "invalidToolData"
        );
        self.db.execute(
            "INSERT INTO inbox VALUES(?,?,?,?)",
            params![self.active_profile()?, n.id, n.text, n.created],
        )?;
        Ok(())
    }

    pub(super) fn capture(&self, id: &str, text: &str) -> Result<Value> {
        let old = self
            .db
            .query_row(
                "SELECT body FROM inbox WHERE profile=? AND id=?",
                params![self.active_profile()?, id],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        if let Some(body) = old {
            ensure!(body == text, "externalConflict");
        } else {
            self.insert_note(&Note {
                id: id.into(),
                text: text.into(),
                created: now()?,
            })?;
        }
        Ok(Value::Null)
    }

    fn consume(&self, id: &str) -> Result<()> {
        ensure!(
            self.db.execute(
                "DELETE FROM inbox WHERE profile=? AND id=?",
                params![self.active_profile()?, id]
            )? == 1,
            "externalConflict"
        );
        Ok(())
    }

    pub(super) fn convert_event(&self, id: &str, event: EventInput) -> Result<Value> {
        let tx = self.db.unchecked_transaction()?;
        self.consume(id)?;
        let result = self.save_event(None, event)?;
        tx.commit()?;
        Ok(result)
    }

    pub(super) fn convert_note(
        &self,
        id: &str,
        folder: &str,
        name: &str,
        content: &str,
        version: Option<String>,
    ) -> Result<Value> {
        let (p, root) = self.catalog()?;
        let ext = files::suffix(name)?;
        ensure!(
            ext == files::MARKDOWN || (version.is_some() && ext == files::BOARD),
            "unknownFormat"
        );
        files::validate_content(name, content)?;
        let path = files::child(&files::directory(&root, Some(folder))?, name)?;
        let stage = files::stage(&root)?;
        let mut moves = vec![];
        if let Some(ref expected) = version {
            ensure!(
                self.read_draft(folder, name)?["version"] == *expected,
                "externalConflict"
            );
            moves.push((path.clone(), stage.path().join("old")));
        } else {
            ensure!(!path.try_exists()?, "alreadyExists");
        }
        let new = stage.path().join("new");
        files::write(&new, content, true)?;
        moves.push((new, path));
        self.publish(stage, moves, || {
            self.consume(id)?;
            if version.is_none() {
                Catalog {
                    db: &self.db,
                    profile: p,
                    root: &root,
                }
                .record_new(folder, name)?;
            }
            search::dirty(&self.db, p, folder, name)
        })?;
        Ok(Value::Null)
    }
}
