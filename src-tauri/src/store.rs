pub mod agents;
pub(crate) mod catalog;
mod personal;
mod recurrence;
mod records;
mod search;
mod system;
pub mod transfer;
mod versions;

use crate::{archive, files};
use anyhow::{bail, ensure, Result};
use catalog::Catalog;
use personal::EventInput;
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
    #[serde(default = "enabled")]
    ui_sounds: bool,
    #[serde(default = "enabled")]
    ui_animations: bool,
    remember: bool,
    #[serde(default)]
    auto_check_updates: bool,
}

fn enabled() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "light".into(),
            language: "ru".into(),
            fullscreen: false,
            ui_sounds: enabled(),
            ui_animations: enabled(),
            remember: false,
            auto_check_updates: false,
        }
    }
}

#[derive(Deserialize)]
pub struct RecordChange{kind:String,id:String,previous:Value,row:Value}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Request {
    QuickContext,
    LocalState {
        key: String,
    },
    SaveLocal {
        key: String,
        data: Value,
    },
    Trash,
    RestoreTrash {
        id: String,
        destination: Option<String>,
        rename: bool,
    },
    PurgeTrash {
        ids: Vec<String>,
    },
    ExpireTrash,
    Inbox,
    Capture {
        id: String,
        text: String,
    },
    ConvertNote {
        id: String,
        folder: String,
        name: String,
        content: String,
        version: Option<String>,
    },
    ConvertEvent {
        id: String,
        event: EventInput,
    },
    IndexBatch,
    Search {
        query: String,
        source: String,
        folder: String,
        extension: String,
    },
    Bootstrap,
    Agents {
        action: Value,
    },
    Revision,
    ReadDraft {
        folder: String,
        name: String,
    },
    SaveDraft {
        folder: String,
        name: String,
        content: String,
        version: String,
    },
    CopyDraft {
        folder: String,
        name: String,
        content: String,
    },
    Guarded {
        revision: i64,
        request: Box<Request>,
    },
    RecordBatch {changes: Vec<RecordChange>},
    CompareRecord {
        kind: String,
        id: String,
        previous: Value,
        row: Value,
    },
    MarkOpened {
        folder: String,
        name: String,
    },
    TodaySummary {
        date: String,
        start: i64,
        end: i64,
    },
    DiaryPhoto{id:String,thumb:bool},
    Recordings {
        id: Option<String>,
    },
    ListRecords {
        kind: String,
    },
    SaveRecord {
        kind: String,
        row: Value,
    },
    DeleteRecord {
        kind: String,
        id: String,
    },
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
    SetAvatar {
        avatar: Option<String>,
    },
    SetToolFavorite {
        tool: String,
        favorite: bool,
    },
    #[serde(rename_all = "camelCase")]
    SetToolLayout {
        tool_order: Vec<String>,
        favorite_tools: Vec<String>,
    },
    PreviewRule {start:String,rule:recurrence::Rule},
    CalendarExceptions,
    ChangeOccurrence {id:String,scope:String},
    ListReminders,
    ResolveReminder {
        id: String,
        rule: String,
        until: Option<u64>,
    },
    ListCalendarEvents {
        start: String,
        end: String,
    },
    CreateCalendarEvent {
        event: EventInput,
    },
    UpdateCalendarEvent {
        id: String,
        event: EventInput,
    },
    DeleteCalendarEvent {
        id: String,
    },
    List,
    SetFolderPreferences {
        folder: String,
        preferences: catalog::Preferences,
    },
    MoveItem {
        folder: String,
        name: Option<String>,
        destination: Option<String>,
    },
    SetFolderPinned {
        folder: String,
        pinned: bool,
    },
    Properties {
        folder: String,
        name: Option<String>,
    },
    Reveal {
        folder: String,
        name: Option<String>,
    },
    ExportFolder {
        folder: String,
    },
    CreateFolder {
        parent: Option<String>,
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
        fs::create_dir_all(&path)?;
        let _lock = versions::lock(&path)?;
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

             CREATE TABLE IF NOT EXISTS profile_avatars (
                 profile TEXT PRIMARY KEY REFERENCES profiles(id) ON DELETE CASCADE,
                 avatar TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS favorite_tools (
                 profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                 tool TEXT NOT NULL,
                 PRIMARY KEY(profile,tool)
             );

             CREATE TABLE IF NOT EXISTS tool_order (
                 profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                 tool TEXT NOT NULL,
                 position INTEGER NOT NULL,
                 favorite_position INTEGER,
                 PRIMARY KEY(profile,tool)
             );

             CREATE TABLE IF NOT EXISTS calendar_events (
                 profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                 id TEXT NOT NULL,
                 title TEXT NOT NULL,
                 description TEXT NOT NULL,
                 start TEXT NOT NULL,
                 end TEXT NOT NULL,
                 all_day INTEGER NOT NULL,
                 color TEXT NOT NULL,
                 PRIMARY KEY(profile,id)
             );
             CREATE INDEX IF NOT EXISTS calendar_range ON calendar_events(profile,start,end);

             CREATE TABLE IF NOT EXISTS items (
                 profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                 folder TEXT NOT NULL,
                 name TEXT NOT NULL,
                 created INTEGER,
                 pinned INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY(profile,folder,name)
             );

             CREATE TABLE IF NOT EXISTS config (
                 id INTEGER PRIMARY KEY CHECK(id=1),
                 settings TEXT NOT NULL,
                 remembered TEXT REFERENCES profiles(id) ON DELETE SET NULL
             );",
        )?;

        records::init(&db)?;
        if !db.query_row("SELECT EXISTS(SELECT 1 FROM pragma_table_info('calendar_events') WHERE name='reminders')", [], |row| row.get::<_,bool>(0))? {
            db.execute_batch("BEGIN;
                ALTER TABLE calendar_events ADD COLUMN reminders TEXT NOT NULL DEFAULT '[]';
                ALTER TABLE calendar_events ADD COLUMN series TEXT;
                COMMIT;")?;
        }
        if !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('items') WHERE name='uid')",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            db.execute_batch(
                "BEGIN;
          ALTER TABLE items ADD COLUMN uid TEXT;
          ALTER TABLE items ADD COLUMN opened INTEGER;
          UPDATE items SET uid=lower(hex(randomblob(16))) WHERE name!='';
          CREATE UNIQUE INDEX item_uid ON items(profile,uid);
          CREATE TRIGGER item_identity AFTER INSERT ON items WHEN NEW.name!='' AND NEW.uid IS NULL
          BEGIN UPDATE items SET uid=lower(hex(randomblob(16))) WHERE rowid=NEW.rowid; END;
          COMMIT;",
            )?;
        }
        agents::init(&db)?;
        transfer::init(&db)?;
        system::init(&db)?;
        let has_preferences: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('items') WHERE name='preferences')",
            [],
            |row| row.get(0),
        )?;
        if !has_preferences {
            db.execute("ALTER TABLE items ADD COLUMN preferences TEXT", [])?;
        }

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

        store.recover()?;
        Ok(store)
    }

    fn recover(&self) -> Result<()> {
        self.recover_transfer()?;
        self.recover_system()?;

        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();

            if name.starts_with(".inote-stage-") {
                files::checked(&entry.path())?;
                fs::remove_dir_all(entry.path())?;
                continue;
            }

            if let Some(id) = name.strip_prefix(".backup-") {
                Uuid::parse_str(id)?;
                let root = self.directory.join(id);
                let exists: bool = self.db.query_row(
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

        Ok(())
    }

    fn settings(&self) -> Result<Settings> {
        Self::read_settings(&self.db)
    }

    fn read_settings(db: &Connection) -> Result<Settings> {
        let raw: String = db.query_row("SELECT settings FROM config", [], |r| r.get(0))?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn active_profile(&self) -> Result<&str> {
        self.active
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("sessionChanged"))
    }

    fn snapshot(&self) -> Result<Value> {
        let mut stmt = self.db.prepare(
            "SELECT id,login,avatar FROM profiles
             LEFT JOIN profile_avatars ON profile=id ORDER BY normalized",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "login": row.get::<_, String>(1)?,
                "avatar": row.get::<_, Option<String>>(2)?,
            }))
        })?;

        let (order, favorites) = self.tool_layout()?;

        Ok(json!({
            "profiles": rows.collect::<rusqlite::Result<Vec<_>>>()?,
            "favoriteTools": favorites,
            "toolOrder": order,
            "active": self.active,
            "externalRevision": if self.active.is_some(){self.external_revision()?}else{0},
            "settings": self.settings()?,
        }))
    }

    pub fn run(
        &mut self,
        expected: Option<&str>,
        req: Request,
        zip: Option<&Path>,
    ) -> Result<Value> {
        let _lock = self.lock()?;
        ensure!(
            matches!(req, Request::Bootstrap) || self.active.as_deref() == expected,
            "sessionChanged"
        );
        let req = match req {
            Request::Guarded { revision, request } => {
                ensure!(self.external_revision()? == revision, "externalConflict");
                *request
            }
            req => req,
        };
        let profile = self.active.clone();
        let write = Self::changes_data(&req);
        let result = self.execute(expected, req, zip)?;
        if let Some(id) = profile.filter(|_| write) {
            self.bump(&id, false)?;
        }
        Ok(result)
    }

    fn execute(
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
            Request::LocalState { key } => self.local_state_value(&key),
            Request::SaveLocal { key, data } => self.save_local(&key, data),
            Request::Trash => self.trash(),
            Request::RestoreTrash {
                id,
                destination,
                rename,
            } => self.restore_trash(&id, destination, rename),
            Request::PurgeTrash { ids } => self.purge(&ids),
            Request::ExpireTrash => self.expire(),
            Request::Inbox => self.inbox(),
            Request::Capture { id, text } => self.capture(&id, &text),
            Request::ConvertNote {
                id,
                folder,
                name,
                content,
                version,
            } => self.convert_note(&id, &folder, &name, &content, version),
            Request::ConvertEvent { id, event } => self.convert_event(&id, event),
            Request::IndexBatch => self.index_batch(),
            Request::Search {
                query,
                source,
                folder,
                extension,
            } => self.search(&query, &source, &folder, &extension),
            Request::DeleteFolder { name } => self.discard(&name, None),
            Request::DeleteDocument { folder, name } => self.discard(&folder, Some(&name)),
            Request::Clear => self.clear_files(),
            Request::Bootstrap => self.snapshot(),
            Request::QuickContext => {
                Ok(json!({"profile":self.active_profile()?,"settings":self.settings()?}))
            }
            Request::RecordBatch{changes}=>{
                let tx=self.db.unchecked_transaction()?;
                for change in changes{
                    let RecordChange{kind,id,previous,row}=change;
                    let table=records::table(&kind)?;
                    let current=self.db.query_row(&format!("SELECT data FROM {table} WHERE profile=? AND id=?"),params![self.active_profile()?,id],|r|r.get::<_,String>(0)).optional()?;
                    let actual=current.map(|v|serde_json::from_str::<Value>(&v)).transpose()?.unwrap_or(Value::Null);
                    ensure!(actual==previous,"externalConflict");
                    if row.is_null(){self.delete_record(&kind,&id)?;}
                    else{ensure!(row["id"]==id,"invalidToolData");self.save_record(&kind,row)?;}
                }
                tx.commit()?;
                Ok(Value::Null)
            }
            Request::CompareRecord {
                kind,
                id,
                previous,
                row,
            } => {
                let table = records::table(&kind)?;
                let current = self
                    .db
                    .query_row(
                        &format!("SELECT data FROM {table} WHERE profile=? AND id=?"),
                        params![self.active_profile()?, id],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()?;
                let data = match current {
                    Some(raw) => serde_json::from_str::<Value>(&raw)?,
                    None => Value::Null,
                };
                ensure!(data == previous, "externalConflict");
                if row.is_null() {
                    return self.delete_record(&kind, &id);
                }
                ensure!(row["id"] == id, "invalidToolData");
                self.save_record(&kind, row)
            }
            Request::Revision => Ok(json!(self.external_revision()?)),
            Request::Agents { action } => self.manage_agents(action),
            Request::ReadDraft { folder, name } => self.read_draft(&folder, &name),
            Request::SaveDraft {
                folder,
                name,
                content,
                version,
            } => {
                let actual = self
                    .read_draft(&folder, &name)
                    .map_err(|_| anyhow::anyhow!("externalConflict"))?;
                ensure!(actual["version"] == version, "externalConflict");
                let next = versions::draft_version(actual["uid"].as_str().unwrap(), &content);
                self.execute(
                    expected,
                    Request::Save {
                        folder,
                        name,
                        content,
                    },
                    None,
                )?;
                Ok(json!(next))
            }
            Request::CopyDraft {
                folder,
                name,
                content,
            } => self.create_with_content(&folder, &name, &content),
            Request::TodaySummary { date, start, end } => self.today_summary(&date, start, end),
            Request::ListRecords { kind } => self.list_records(&kind),
            Request::DiaryPhoto{id,thumb}=>{
                let data:String=self.db.query_row("SELECT json_extract(data,?3) FROM diary_photos WHERE profile=?1 AND id=?2",params![self.active_profile()?,id,if thumb{"$.thumb"}else{"$.data"}],|r|r.get(0))?;
                Ok(json!(data))
            }
            Request::Recordings { id } => self.recordings(id),
            Request::SaveRecord { kind, row } => self.save_record(&kind, row),
            Request::DeleteRecord { kind, id } => self.delete_record(&kind, &id),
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
                self.remove_tree(&known, true)?;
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
            Request::SetAvatar { avatar } => self.set_avatar(avatar),
            Request::SetToolFavorite { tool, favorite } => self.set_tool_favorite(&tool, favorite),
            Request::SetToolLayout {
                tool_order,
                favorite_tools,
            } => self.set_tool_layout(&tool_order, &favorite_tools),
            Request::PreviewRule{start,rule}=>recurrence::preview(&start,rule),
            Request::CalendarExceptions=>self.series_index(true),
            Request::ChangeOccurrence{id,scope}=>self.change_series(&id,None,&scope),
            Request::ListReminders => self.reminder_events(),
            Request::ResolveReminder { id, rule, until } => {
                self.resolve_reminder(&id, &rule, until)
            }
            Request::ListCalendarEvents { start, end } => self.list_events(&start, &end),
            Request::CreateCalendarEvent { event } => self.save_event(None, event),
            Request::UpdateCalendarEvent { id, event } => self.save_event(Some(id), event),
            Request::DeleteCalendarEvent { id } => self.delete_event(&id),
            request => {
                let profile = self
                    .active
                    .as_deref()
                    .ok_or_else(|| anyhow::anyhow!("sessionChanged"))?;
                let root = self.directory.join(profile);
                files::checked(&root)?;
                let tx = self.db.transaction()?;
                let catalog = Catalog {
                    db: &tx,
                    profile,
                    root: &root,
                };
                let mut result = Value::Null;

                match request {
                    Request::List => result = json!(catalog.list()?),
                    Request::MarkOpened { folder, name } => {
                        files::item_path(&root, &folder, Some(&name))?;
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)?
                            .as_millis() as i64;
                        tx.execute(
                            "UPDATE items SET opened=? WHERE profile=? AND folder=? AND name=?",
                            params![now, profile, folder, name],
                        )?;
                        result = json!(now);
                    }
                    Request::Properties { folder, name } => {
                        result = catalog.properties(&folder, name.as_deref())?;
                    }
                    Request::SetFolderPreferences {
                        folder,
                        preferences,
                    } => {
                        files::directory(&root, Some(&folder))?;
                        catalog.metadata(&folder, "")?;
                        tx.execute(
                            "UPDATE items SET preferences=? WHERE profile=? AND folder=? AND name=''",
                            params![serde_json::to_string(&preferences)?, profile, folder],
                        )?;
                    }
                    Request::MoveItem {
                        folder,
                        name,
                        destination,
                    } => {
                        if let Some(name) = name {
                            let target = destination
                                .as_deref()
                                .ok_or_else(|| anyhow::anyhow!("invalidPath"))?;
                            catalog.relocate_document(&folder, &name, target, &name)?;
                        } else {
                            catalog.relocate_folder(
                                &folder,
                                destination.as_deref(),
                                files::basename(&folder),
                            )?;
                        }
                    }
                    Request::SetFolderPinned { folder, pinned } => {
                        files::item_path(&root, &folder, None)?;
                        catalog.metadata(&folder, "")?;
                        tx.execute(
                            "UPDATE items SET pinned=? WHERE profile=? AND folder=? AND name=''",
                            params![pinned, profile, folder],
                        )?;
                    }
                    Request::Reveal { folder, name } => {
                        let path = files::item_path(&root, &folder, name.as_deref())?;
                        result = json!(path);
                    }
                    Request::ExportFolder { folder } => {
                        let downloads = zip.ok_or_else(|| anyhow::anyhow!("invalidPath"))?;
                        ensure!(
                            !downloads
                                .canonicalize()?
                                .starts_with(self.directory.parent().unwrap().canonicalize()?),
                            "invalidPath"
                        );
                        result = json!(archive::export_folder(&catalog, folder, downloads)?);
                    }
                    Request::CreateFolder { parent, name } => {
                        let dir = files::directory(&root, parent.as_deref())?;
                        let path = files::child(&dir, &name)?;
                        let folder = files::joined(parent.as_deref(), &name);
                        ensure!(!path.try_exists()?, "alreadyExists");

                        catalog.forget_folder(&folder)?;
                        catalog.record_new(&folder, "")?;
                        fs::create_dir(path)?;
                    }
                    Request::RenameFolder { name, to } => {
                        catalog.relocate_folder(&name, files::parent(&name), &to)?;
                    }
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
                            catalog.list()?;
                            archive::import(&catalog, path)?;
                        } else {
                            archive::export(&catalog, path)?;
                        }

                        result = json!(true);
                    }
                    Request::CreateDocument { folder, name } => {
                        let ext = files::suffix(&name)?;
                        let path = files::child(&files::directory(&root, Some(&folder))?, &name)?;
                        let initial = match ext {
                            files::PDF => bail!("invalidDocument"),
                            files::BOARD => {
                                crate::board::initial(&Self::read_settings(&tx)?.language)
                            }
                            files::DIAGRAM => files::EMPTY_GRAPH.to_owned(),
                            files::SEQUENCE => "sequenceDiagram".to_owned(),
                            files::MARKDOWN => String::new(),
                            _ => {
                                crate::documents::initial(ext, &Self::read_settings(&tx)?.language)
                            }
                        };

                        catalog.record_new(&folder, &name)?;
                        files::write(&path, &initial, true)?;
                    }
                    Request::Read { folder, name } => {
                        let content =
                            fs::read_to_string(files::item_path(&root, &folder, Some(&name))?)?;
                        files::validate_content(&name, &content)?;
                        return Ok(json!(content));
                    }
                    Request::Save {
                        folder,
                        name,
                        content,
                    } => {
                        files::validate_content(&name, &content)?;
                        let path = files::item_path(&root, &folder, Some(&name))?;
                        catalog.metadata(&folder, &name)?;
                        files::write(&path, &content, false)?;
                        search::dirty(&tx, profile, &folder, &name)?;
                    }
                    Request::RenameDocument { folder, name, to } => {
                        catalog.relocate_document(&folder, &name, &folder, &to)?;
                    }
                    _ => bail!("unknownOperation"),
                }
                tx.commit()?;
                Ok(result)
            }
        }
    }
}

#[cfg(test)]
mod tests;
