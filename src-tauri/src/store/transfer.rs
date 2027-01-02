//! Logical, single-profile snapshots. This module has no network access or Git credentials.
use super::*;
use std::collections::{BTreeMap, HashSet};

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS sync_versions(
            profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
            repository INTEGER NOT NULL, snapshot TEXT NOT NULL, revision INTEGER NOT NULL,
            PRIMARY KEY(profile,repository)
        );
        CREATE TABLE IF NOT EXISTS sync_import(
            id INTEGER PRIMARY KEY CHECK(id=1), profile TEXT NOT NULL, stage TEXT NOT NULL,
            existed INTEGER NOT NULL, committed INTEGER NOT NULL DEFAULT 0
        );",
    )?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileData {
    format: u32,
    pub id: String,
    pub login: String,
    avatar: Option<String>,
    order: Vec<String>,
    favorites: Vec<String>,
    events: Vec<Value>,
    #[serde(default)]
    inbox: Option<Vec<super::system::Note>>,
    records: BTreeMap<String, Vec<Value>>,
    items: Vec<Item>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    path: String,
    uid: String,
    created: Option<i64>,
    opened: Option<i64>,
    pinned: bool,
    preferences: Option<catalog::Preferences>,
    content: Option<String>,
}

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct LocalState {
    pub revision: Option<i64>,
    pub base: Option<String>,
    pub possibly_changed: bool,
    pub tracking: bool,
}

fn identity(id: &str) -> Result<()> {
    ensure!(Uuid::parse_str(id)?.to_string() == id, "invalidProfile");
    Ok(())
}

impl Store {
    fn check_session(&self, expected: Option<&str>) -> Result<()> {
        ensure!(self.active.as_deref() == expected, "sessionChanged");
        Ok(())
    }

    fn local_state(&self, id: &str, repo: u64) -> Result<LocalState> {
        identity(id)?;
        Ok(self.db.query_row(
            "SELECT COALESCE(s.revision,0),v.snapshot,v.revision,
             EXISTS(SELECT 1 FROM time_entries WHERE profile=p.id AND (json_extract(data,'$.end') IS NULL OR json_extract(data,'$.paused')=1))
             FROM profiles p LEFT JOIN mcp_state s ON s.profile=p.id
             LEFT JOIN sync_versions v ON v.profile=p.id AND v.repository=? WHERE p.id=?",
            params![repo,id],
            |r| {
                let revision = r.get(0)?;
                Ok(LocalState {revision: Some(revision), base:r.get(1)?,
                    possibly_changed:r.get::<_,Option<i64>>(2)?.is_some_and(|v| v!=revision),
                    tracking:r.get(3)?})
            },
        ).optional()?.unwrap_or_default())
    }

    pub fn transfer_state(
        &self,
        expected: Option<&str>,
        id: &str,
        repo: u64,
    ) -> Result<LocalState> {
        let _lock = self.lock()?;
        self.check_session(expected)?;
        self.local_state(id, repo)
    }

    fn note_version(&self, id: &str, repo: u64, snapshot: &str, revision: i64) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO sync_versions(profile,repository,snapshot,revision) VALUES(?,?,?,?)",params![id,repo,snapshot,revision])?;
        Ok(())
    }

    // Only the revision captured *before* the network call has been published.
    pub fn published(&self, id: &str, repo: u64, snapshot: &str, revision: i64) -> Result<()> {
        let _lock = self.lock()?;
        self.check_session(Some(id))?;
        self.note_version(id, repo, snapshot, revision)
    }

    pub fn export_profile(&self, expected: &str, repo: u64) -> Result<(ProfileData, LocalState)> {
        let _lock = self.lock()?;
        self.check_session(Some(expected))?;
        let id = self.active_profile()?;
        let state = self.local_state(id, repo)?;
        let root = self.directory.join(id);
        let catalog = Catalog {
            db: &self.db,
            profile: id,
            root: &root,
        };
        let now = i64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis(),
        )?;
        let (login, avatar) = self.db.query_row(
            "SELECT login, avatar FROM profiles LEFT JOIN profile_avatars ON profile=id WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (order, favorites) = self.tool_layout()?;
        let Value::Array(events) = self.event_rows("ORDER BY id", &[])? else {
            bail!("invalidEvent");
        };

        let mut records = BTreeMap::new();
        for &(kind, _) in records::TABLES {
            let Value::Array(mut rows) = self.list_records(kind)? else {
                bail!("invalidToolData")
            };
            // Recreate row order on import. Children follow their parents in TABLES.
            rows.reverse();
            for row in &mut rows {
                if kind == "time_entries" && row["paused"] == true {
                    row["paused"] = json!(false);
                }
                if kind == "time_entries" && row["end"].is_null() {
                    let start = row["start"]
                        .as_i64()
                        .ok_or_else(|| anyhow::anyhow!("invalidToolData"))?;
                    row["end"] = json!(now.max(start.saturating_add(1)));
                }
                records::validate(kind, row)?;
            }
            records.insert(kind.to_owned(), rows);
        }

        let mut meta=self.db.prepare("SELECT uid,created,opened,pinned,preferences FROM items WHERE profile=? AND folder=? AND name=?")?;
        let mut items = Vec::new();
        for folder in files::tree(&root, None)? {
            for name in std::iter::once(String::new()).chain(folder.documents) {
                catalog.metadata(&folder.path, &name)?;
                let (uid, created, opened, pinned, prefs) =
                    meta.query_row(params![id, folder.path, name], |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get::<_, Option<String>>(4)?,
                        ))
                    })?;
                let (path, content) = if name.is_empty() {
                    (folder.path.clone(), None)
                } else {
                    let data =
                        fs::read_to_string(files::item_path(&root, &folder.path, Some(&name))?)?;
                    files::validate_content(&name, &data)?;
                    (format!("{}/{}", folder.path, name), Some(data))
                };
                items.push(Item {
                    path,
                    uid,
                    created,
                    opened,
                    pinned,
                    preferences: prefs.as_deref().map(serde_json::from_str).transpose()?,
                    content,
                });
            }
        }
        items.sort_by(|a, b| a.path.cmp(&b.path));
        Ok((
            ProfileData {
                format: 4,
                inbox: Some(serde_json::from_value(self.inbox()?)?),
                id: id.to_owned(),
                login,
                avatar,
                order,
                favorites,
                events,
                records,
                items,
            },
            state,
        ))
    }

    fn save_profile_data(&self, mut data: ProfileData, login: &str) -> Result<()> {
        let id = self.active_profile()?;
        ensure!(
            login.trim() == login
                && !login.is_empty()
                && login.chars().count() <= 80
                && !login.chars().any(char::is_control),
            "invalidLogin"
        );
        let taken: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM profiles WHERE normalized=? AND id!=?)",
            params![login.to_lowercase(), id],
            |r| r.get(0),
        )?;
        ensure!(!taken, "loginTaken");
        self.db.execute("INSERT INTO profiles(id,login,normalized) VALUES(?,?,?) ON CONFLICT(id) DO UPDATE SET login=excluded.login,normalized=excluded.normalized",params![id,login,login.to_lowercase()])?;

        if data.format >= 2 {
            let notes = data
                .inbox
                .take()
                .ok_or_else(|| anyhow::anyhow!("invalidSnapshot"))?;
            self.db.execute("DELETE FROM inbox WHERE profile=?", [id])?;
            for note in notes {
                self.insert_note(&note)?;
            }
        } else {
            ensure!(data.inbox.is_none(), "invalidSnapshot");
        }

        for table in ["items", "calendar_events", "profile_avatars"] {
            self.db
                .execute(&format!("DELETE FROM {table} WHERE profile=?"), [id])?;
        }
        if let Some(avatar) = data.avatar {
            personal::validate_avatar(&avatar)?;
            self.db.execute(
                "INSERT INTO profile_avatars VALUES(?,?)",
                params![id, avatar],
            )?;
        }
        // Retain the user's ordering. write_layout also rejects duplicate IDs.
        let legacy = data.format < 4
            && data.order.len() == 20
            && data
                .order
                .iter()
                .all(|id| personal::TOOLS[..20].contains(&id.as_str()));
        if legacy
            || (data.format < 4
                && data.order.len() == 25
                && data
                    .order
                    .iter()
                    .all(|id| personal::TOOLS[..25].contains(&id.as_str())))
        {
            let count = data.order.len();
            data.order
                .extend(personal::TOOLS[count..].iter().map(|s| s.to_string()));
        }
        self.write_layout(&data.order, &data.favorites)?;
        for event in data.events {
            let key = event["id"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("invalidEvent"))?
                .to_owned();
            identity(&key)?;
            self.write_event(&key, serde_json::from_value(event)?, false)?;
        }
        for &(kind, _) in records::TABLES.iter().rev() {
            self.db
                .execute(&format!("DELETE FROM {kind} WHERE profile=?"), [id])?;
        }
        for &(kind, _) in records::TABLES {
            if data.format < 4
                && matches!(kind, "tournaments" | "widget_preferences")
                && !data.records.contains_key(kind)
            {
                continue;
            }
            if data.format < 3
                && matches!(
                    kind,
                    "finance_accounts"
                        | "finance_budgets"
                        | "finance_schedules"
                        | "diary_photos"
                        | "diary_preferences"
                        | "tracking_preferences"
                        | "calendar_rules"
                )
                && !data.records.contains_key(kind)
            {
                continue;
            }
            if legacy
                && matches!(kind, "world_clocks" | "recorder_preferences" | "recordings")
                && !data.records.contains_key(kind)
            {
                continue;
            }
            for row in data
                .records
                .remove(kind)
                .ok_or_else(|| anyhow::anyhow!("invalidSnapshot"))?
            {
                ensure!(
                    kind != "time_entries" || !row["end"].is_null(),
                    "invalidToolData"
                );
                self.write_record(kind, row, true)?;
            }
        }
        ensure!(data.records.is_empty(), "invalidSnapshot");

        let mut stmt=self.db.prepare("INSERT INTO items(profile,folder,name,uid,created,opened,pinned,preferences) VALUES(?,?,?,?,?,?,?,?)")?;
        for item in data.items {
            let (folder, name) = if item.content.is_some() {
                item.path
                    .rsplit_once('/')
                    .ok_or_else(|| anyhow::anyhow!("invalidPath"))?
            } else {
                (item.path.as_str(), "")
            };
            stmt.execute(params![
                id,
                folder,
                name,
                item.uid,
                item.created,
                item.opened,
                item.pinned,
                item.preferences
                    .map(|p| serde_json::to_string(&p))
                    .transpose()?
            ])?;
        }
        self.db.execute(
            "DELETE FROM mcp_actions WHERE profile=? AND status IN ('pending','draft')",
            [id],
        )?;
        // Never import grants or silently re-enable a grant whose folder reappeared.
        self.db
            .execute("UPDATE mcp_state SET enabled=0 WHERE profile=?", [id])?;
        self.bump(id, true)
    }

    pub fn import_profile(
        &mut self,
        expected: Option<&str>,
        data: ProfileData,
        rename: Option<&str>,
        guard: Option<i64>,
        repo: u64,
        snapshot: &str,
    ) -> Result<()> {
        let _lock = self.lock()?;
        self.check_session(expected)?;
        ensure!(matches!(data.format, 1..=4), "unsupportedFormat");
        let legacy = data.format == 1;
        let id = data.id.clone();
        let state = self.local_state(&id, repo)?;
        ensure!(state.revision == guard, "externalConflict");
        ensure!(!state.tracking, "tracking");
        let existed = guard.is_some();
        let login = if existed {
            self.db
                .query_row("SELECT login FROM profiles WHERE id=?", [&id], |r| {
                    r.get::<_, String>(0)
                })?
        } else {
            rename.unwrap_or(&data.login).to_owned()
        };

        let root = self.directory.join(&id);
        ensure!(root.try_exists()? == existed, "invalidPath");
        let stage = files::stage(&root)?;
        let next = stage.path().join("next");
        fs::create_dir(&next)?;
        if existed {
            preserve_other_files(&root, &next)?;
        }
        prepare_items(&next, &data.items)?;

        // Record intent before either rename. The commit flag and profile rows
        // change in the very same SQLite transaction, including after a crash.
        let name = stage
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        self.db.execute(
            "INSERT INTO sync_import(id,profile,stage,existed) VALUES(1,?,?,?)",
            params![id, name, existed],
        )?;
        let journal = stage.keep();
        let previous = self.active.replace(id.clone());
        let result = (|| -> Result<()> {
            let tx = self.db.unchecked_transaction()?;
            self.save_profile_data(data, &login)?;
            let revision = self.local_state(&id, repo)?.revision.unwrap();
            self.note_version(&id, repo, snapshot, revision)?;
            if legacy && !self.inbox()?.as_array().unwrap().is_empty() {
                self.bump(&id, false)?;
            }
            self.db
                .execute("UPDATE sync_import SET committed=1 WHERE id=1", [])?;
            if existed {
                fs::rename(&root, journal.join("old"))?;
            }
            fs::rename(&next, &root)?;
            tx.commit()?;
            Ok(())
        })();
        self.active = previous;
        self.recover_transfer()?;
        result
    }

    pub(super) fn recover_transfer(&self) -> Result<()> {
        let row = self
            .db
            .query_row(
                "SELECT profile,stage,existed,committed FROM sync_import WHERE id=1",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, bool>(2)?,
                        r.get::<_, bool>(3)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, name, existed, committed)) = row else {
            return Ok(());
        };
        identity(&id)?;
        ensure!(
            name.strip_prefix(".inote-stage-")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric())),
            "invalidPath"
        );
        let stage = self.directory.join(name);
        let root = self.directory.join(&id);
        if !committed && stage.try_exists()? {
            files::checked(&stage)?;
            let old = stage.join("old");
            if old.try_exists()? || !existed {
                if root.try_exists()? {
                    fs::rename(&root, stage.join("next"))?;
                }
                if existed {
                    files::checked(&old)?;
                    fs::rename(old, &root)?;
                }
            }
        }
        ensure!(root.try_exists()? == (existed || committed), "storage");
        if stage.try_exists()? {
            files::checked(&stage)?;
            fs::remove_dir_all(stage)?;
        }
        self.db.execute("DELETE FROM sync_import WHERE id=1", [])?;
        Ok(())
    }
}

fn preserve_other_files(root: &Path, next: &Path) -> Result<()> {
    let mut folders = files::tree(root, None)?;
    archive::copy_tree(root, next)?;
    folders.sort_by_key(|f| std::cmp::Reverse(f.path.len()));
    for folder in folders {
        let dir = files::directory(next, Some(&folder.path))?;
        for name in folder.documents {
            fs::remove_file(files::child(&dir, &name)?)?;
        }
        if fs::read_dir(&dir)?.next().is_none() {
            fs::remove_dir(dir)?;
        }
    }
    Ok(())
}

fn prepare_items(next: &Path, items: &[Item]) -> Result<()> {
    use std::io::Write;
    let mut folders = HashSet::new();
    let mut paths = HashSet::new();
    for item in items {
        ensure!(
            item.uid.len() == 32 && item.uid.bytes().all(|c| c.is_ascii_hexdigit()),
            "invalidSnapshot"
        );
        ensure!(paths.insert(item.path.to_lowercase()), "invalidPath");
        let parent = files::parent(&item.path);
        ensure!(parent.is_none_or(|p| folders.contains(p)), "invalidPath");
        let dir = files::directory(next, parent)?;
        let name = files::basename(&item.path);
        let path = files::child(&dir, name)?;
        if let Some(content) = &item.content {
            ensure!(parent.is_some(), "invalidPath");
            files::suffix(name)?;
            files::validate_content(name, content)?;
            let mut out = fs::File::create_new(path)?;
            out.write_all(content.as_bytes())?;
            out.sync_all()?;
        } else {
            if !path.try_exists()? {
                fs::create_dir(&path)?;
            }
            ensure!(path.is_dir(), "invalidPath");
            folders.insert(item.path.as_str());
        }
    }
    Ok(())
}
