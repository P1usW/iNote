use super::tools::string;
use super::*;
use std::collections::BTreeSet;
use Action::*;

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS mcp_actions(
        id TEXT PRIMARY KEY, profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        agent TEXT NOT NULL, connection TEXT NOT NULL, session TEXT NOT NULL,
        at INTEGER NOT NULL DEFAULT(unixepoch()), operation TEXT NOT NULL, target TEXT NOT NULL,
        task TEXT NOT NULL,status TEXT NOT NULL,detail TEXT NOT NULL);
        CREATE INDEX IF NOT EXISTS mcp_actions_profile ON mcp_actions(profile,at);
        DELETE FROM mcp_actions WHERE at<unixepoch()-2592000;",
    )?;
    Ok(())
}
#[derive(Clone, Serialize, Deserialize)]
struct Change {
    op: String,
    args: Value,
    action: String,
    file: bool,
    before: Value,
    after: Value,
    target_id: String,
    trash: Option<String>,
}
impl Change {
    fn act(&self) -> Result<Action> {
        Ok(match self.action.as_str() {
            "add" => Add,
            "edit" => Edit,
            "delete" => Delete,
            _ => bail!("invalidArguments"),
        })
    }
    fn target(&self) -> String {
        let mut v = self.args.clone();
        if !self.target_id.is_empty() {
            v["id"] = json!(self.target_id);
        }
        target(&v)
    }

    fn comparison(&self) -> (Value, Value) {
        if self.op == "move_document" {
            return (
                json!({"folder":self.args["folder"],"name":self.args["name"]}),
                json!({"folder":self.args["destination"],"name":self.args["to"]}),
            );
        }
        let name = self.args["name"].as_str().unwrap_or_default();
        let mut before = view(&self.before, name);
        let mut after = view(&self.after, name);
        if self.op == "edit_task" {
            let number = self.args["number"]
                .as_u64()
                .or_else(|| before["nextNumber"].as_u64());
            if let Some(number) = number {
                before = task_view(&before, number);
                after = task_view(&after, number);
            }
        } else if self.op.ends_with("_record") {
            before = self.before["row"].clone();
            after = self.after["row"].clone();
        }

        if self.op == "edit_task" || self.op.ends_with("_record") {
            if let (Some(left), Some(right)) = (before.as_object_mut(), after.as_object_mut()) {
                let unchanged = left
                    .iter()
                    .filter(|(k, v)| {
                        !matches!(k.as_str(), "id" | "number") && right.get(*k) == Some(*v)
                    })
                    .map(|(k, _)| k.clone())
                    .collect::<Vec<_>>();
                for key in unchanged {
                    left.remove(&key);
                    right.remove(&key);
                }
            }
        }
        (before, after)
    }

    fn object_key(&self, after: bool) -> Result<String> {
        if self.file {
            if self.op.ends_with("_folder") {
                let state = if after && self.op == "move_folder" || self.op == "create_folder" {
                    &self.after
                } else {
                    &self.before
                };
                return Ok(format!("folder:{}", string(state, "folder")?));
            }
            let (folder, name) = if after && self.op == "move_document" {
                ("destination", "to")
            } else {
                ("folder", "name")
            };
            return Ok(format!(
                "file:{}/{}",
                string(&self.args, folder)?,
                string(&self.args, name)?
            ));
        }
        if self.op.ends_with("_record") {
            return Ok(format!(
                "record:{}:{}",
                string(&self.args, "kind")?,
                self.target_id
            ));
        }
        if self.op.ends_with("_calendar_event") {
            return Ok(format!(
                "event:{}",
                self.target_id.split('@').next().unwrap_or_default()
            ));
        }
        Ok("profile".into())
    }
}

fn task_view(document: &Value, number: u64) -> Value {
    let task_in = |list: &Value| {
        list.as_array()?
            .iter()
            .find(|t| t["number"] == number)
            .cloned()
    };
    for column in document["columns"].as_array().into_iter().flatten() {
        if let Some(mut item) = task_in(&column["cards"]) {
            item["column"] = column["name"].clone();
            return item;
        }
    }
    task_in(&document["backlog"])
        .or_else(|| task_in(&document["tasks"]))
        .unwrap_or_default()
}
fn target(args: &Value) -> String {
    ["kind", "folder", "name", "id"]
        .iter()
        .filter_map(|k| args[*k].as_str())
        .collect::<Vec<_>>()
        .join("/")
        .chars()
        .take(240)
        .collect()
}
fn view(state: &Value, name: &str) -> Value {
    if let Some(text) = state["content"].as_str() {
        if !name.ends_with(".json") {
            return json!(text);
        }
        if let Ok(mut doc) = serde_json::from_str::<Value>(text) {
            if let Some(obj) = doc.as_object_mut() {
                obj.remove("data");
            }
            return doc;
        }
        return json!(text);
    }
    let mut out = state.clone();
    if let Some(fields) = out.as_object_mut() {
        fields.remove("children");
        fields.remove("data");
    }
    out
}
fn action_name(act: Action) -> &'static str {
    match act {
        Add => "add",
        Edit => "edit",
        Delete => "delete",
        Read => "read",
    }
}
impl Session {
    fn log(
        &self,
        a: &Access,
        op: &str,
        v: &Value,
        status: &str,
        change: Option<&Change>,
    ) -> Result<String> {
        let id = Uuid::new_v4().to_string();
        let profile = self.store.active_profile()?;
        let label = if matches!(status, "denied" | "error") {
            String::new()
        } else {
            change.map_or_else(|| target(v), Change::target)
        };
        let title = change
            .and_then(|_| v["taskTitle"].as_str())
            .filter(|s| s.len() <= 240)
            .unwrap_or_default();
        self.store.db.execute("INSERT INTO mcp_actions(id,profile,agent,connection,session,operation,target,task,status,detail) VALUES(?,?,?,?,?,?,?,?,?,?)",
        params![id,profile,a.name,self.id,self.session_id,op,label,title,status,serde_json::to_string(&change)?])?;
        self.store.db.execute(
            "DELETE FROM mcp_actions WHERE profile=? AND at<unixepoch()-2592000",
            [profile],
        )?;
        Ok(id)
    }
    pub(super) fn log_attempt(&self, a: &Access, op: &str, v: &Value, status: &str) -> Result<()> {
        self.log(a, op, v, status, None)?;
        Ok(())
    }
    pub(super) fn proposal_status(&self, id: &str) -> Result<Value> {
        let status:String=self.store.db.query_row("SELECT status FROM mcp_actions WHERE profile=? AND connection=? AND id=? AND status IN ('pending','draft','approved','rejected','undone')",params![self.store.active_profile()?,self.id,id],|r|r.get(0)).map_err(|_|anyhow::anyhow!("accessDenied"))?;
        Ok(json!({"status":status}))
    }
    fn state(&mut self, a: &Access, c: &Change, after: bool) -> Result<Value> {
        let p = self.store.active_profile()?;
        let v = &c.args;
        let key = &c.target_id;
        if c.file {
            let moved = after && c.op.starts_with("move_");
            let folder = v["folder"].as_str().unwrap_or_default();
            if c.op.ends_with("_folder") {
                let path = if moved {
                    files::joined(
                        v["destination"].as_str().filter(|k| !k.is_empty()),
                        string(v, "to")?,
                    )
                } else if c.op == "create_folder" {
                    files::joined((!folder.is_empty()).then_some(folder), string(v, "name")?)
                } else {
                    folder.to_owned()
                };
                let meta:Option<(String,bool,Option<String>)>=self.store.db.query_row("SELECT uid,pinned,preferences FROM items WHERE profile=? AND folder=? AND name=''",params![p,path],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
                let Some((uid, pinned, preferences)) = meta else {
                    return Ok(Value::Null);
                };
                let mut tree = vec![];
                let root = self.store.directory.join(p);
                for f in files::tree(&root, None)? {
                    if f.path == path || f.path.starts_with(&(path.clone() + "/")) {
                        tree.push(f.path.clone());
                        for name in f.documents {
                            tree.push(format!(
                                "{}/{}:{}",
                                f.path,
                                name,
                                hash(&fs::read_to_string(files::item_path(
                                    &root,
                                    &f.path,
                                    Some(&name)
                                )?)?)
                            ));
                        }
                    }
                }
                tree.sort();
                return Ok(
                    json!({"folder":path,"uid":uid,"pinned":pinned,"preferences":preferences,"tree":hash(&serde_json::to_string(&tree)?)}),
                );
            }
            let (folder, name) = if moved {
                (string(v, "destination")?, string(v, "to")?)
            } else {
                (folder, string(v, "name")?)
            };
            let root = self.store.directory.join(p);
            let dir = files::directory(&root, Some(folder))?;
            if !files::child(&dir, name)?.try_exists()? {
                return Ok(Value::Null);
            }
            return self.store.read_draft(folder, name);
        }
        if c.op.ends_with("_record") {
            if key.is_empty() {
                return Ok(Value::Null);
            }
            let kind = string(v, "kind")?;
            let table = records::table(kind)?;
            let raw: Option<String> = self
                .store
                .db
                .query_row(
                    &format!("SELECT data FROM {table} WHERE profile=? AND id=?"),
                    params![p, key],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(raw) = raw else {
                return Ok(Value::Null);
            };
            let row: Value = serde_json::from_str(&raw)?;
            let mut children = vec![];
            for &(child, parent) in records::TABLES {
                if parent == Some(kind) {
                    let mut stmt = self.store.db.prepare(&format!(
                        "SELECT data FROM {child} WHERE profile=? AND parent=? ORDER BY id"
                    ))?;
                    for child_row in stmt.query_map(params![p, key], |r| r.get::<_, String>(0))? {
                        children.push(
                            json!({"kind":child,"row":serde_json::from_str::<Value>(&child_row?)?}),
                        );
                    }
                }
            }
            return Ok(json!({"row":row,"children":children}));
        }
        if c.op.ends_with("_calendar_event") {
            if let Some((series, _)) = key.split_once('@') {
                let raw: String = self.store.db.query_row(
                    "SELECT data FROM calendar_rules WHERE profile=? AND id=?",
                    params![p, series],
                    |r| r.get(0),
                )?;
                return Ok(serde_json::from_str(&raw)?);
            }
            return Ok(self.store.event_rows("AND id=?2", &[key])?[0].clone());
        }
        self.data(a, "read_profile", Read, &json!({}))
    }
    fn prepare(&mut self, a: &Access, c: &mut Change) -> Result<()> {
        let act = c.act()?;
        if c.op.ends_with("_record") {
            ensure!(
                a.kinds(act).contains(&string(&c.args, "kind")?),
                "accessDenied"
            );
        } else if !c.file {
            ensure!(
                a.section(if c.op.ends_with("_calendar_event") {
                    "calendar"
                } else {
                    "profile"
                })
                .allows(act),
                "accessDenied"
            );
        }
        if c.file {
            let proposed = self.workspace(a, &c.op, act, &c.args, true)?;
            c.before = self.state(a, c, false)?;
            c.after = proposed;
        } else {
            self.store.db.execute_batch("SAVEPOINT proposal")?;
            let result = (|| -> Result<()> {
                if act != Add {
                    c.before = self.state(a, c, false)?;
                }
                let response = self.data(a, &c.op, act, &c.args)?;
                if act == Add {
                    c.target_id = response["id"].as_str().unwrap_or_default().into();
                }
                c.after = self.state(a, c, true)?;
                Ok(())
            })();
            self.store
                .db
                .execute_batch("ROLLBACK TO proposal; RELEASE proposal")?;
            result?;
        }
        Ok(())
    }
    fn write_change(&mut self, a: &Access, c: &mut Change) -> Result<Value> {
        let act = c.act()?;
        let result = if c.file {
            self.workspace(a, &c.op, act, &c.args, false)?
        } else {
            self.data(a, &c.op, act, &c.args)?
        };
        if act == Add && !c.file {
            c.target_id = result["id"].as_str().unwrap_or_default().into();
        }
        if act == Delete && c.file {
            c.trash = Some(self.store.db.query_row(
                "SELECT id FROM trash WHERE profile=? ORDER BY rowid DESC LIMIT 1",
                [self.store.active_profile()?],
                |r| r.get(0),
            )?);
        }
        self.store.bump(self.store.active_profile()?, true)?;
        c.after = self.state(a, c, true)?;
        Ok(result)
    }
    pub(super) fn change(
        &mut self,
        a: &Access,
        op: &str,
        act: Action,
        args: &Value,
        file: bool,
    ) -> Result<Value> {
        let mut c = Change {
            op: op.into(),
            args: args.clone(),
            action: action_name(act).into(),
            file,
            before: Value::Null,
            after: Value::Null,
            target_id: args["id"].as_str().unwrap_or_default().into(),
            trash: None,
        };
        self.prepare(a, &mut c)?;
        let draft = args["draft"] == true;
        if draft || a.policy.approvals.iter().any(|k| k == op) {
            let status = if draft { "draft" } else { "pending" };
            let proposal = self.log(a, op, args, status, Some(&c))?;
            return Ok(json!({"status":status,"proposalId":proposal,"success":false}));
        }
        let mut result = self.write_change(a, &mut c)?;
        self.log(a, op, args, "applied", Some(&c))?;
        result["success"] = json!(true);
        if act != Add {
            result["version"] = json!(self.access()?.revision);
        }
        Ok(result)
    }
}

impl Store {
    pub(super) fn action_list(&self) -> Result<Value> {
        let p = self.active_profile()?;
        self.db.execute(
            "DELETE FROM mcp_actions WHERE profile=? AND at<unixepoch()-2592000",
            [p],
        )?;
        let mut stmt=self.db.prepare("SELECT id,agent,connection,session,at,operation,target,task,status FROM mcp_actions WHERE profile=? AND (status IN ('pending','draft') OR rowid IN (SELECT rowid FROM mcp_actions WHERE profile=? ORDER BY rowid DESC LIMIT 1000)) ORDER BY rowid DESC")?;
        let rows=stmt.query_map(params![p,p],|r|Ok(json!({"id":r.get::<_,String>(0)?,"agent":r.get::<_,String>(1)?,"connection":r.get::<_,String>(2)?,"session":r.get::<_,String>(3)?,"at":r.get::<_,i64>(4)?,"operation":r.get::<_,String>(5)?,"target":r.get::<_,String>(6)?,"task":r.get::<_,String>(7)?,"status":r.get::<_,String>(8)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!(rows))
    }
    fn action(&self, id: &str) -> Result<(String, String, Change)> {
        let (connection,status,raw):(String,String,String)=self.db.query_row("SELECT connection,status,detail FROM mcp_actions WHERE profile=? AND id=? AND at>=unixepoch()-2592000",params![self.active_profile()?,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        Ok((connection, status, serde_json::from_str(&raw)?))
    }
    // Called with workspace.lock held by Store::run. Never reacquire the interprocess lock here.
    fn reviewer(&self, id: String) -> Result<(Session, Access)> {
        let digest = self
            .db
            .query_row(
                "SELECT token_hash FROM mcp_connections WHERE profile=? AND id=?",
                params![self.active_profile()?, id],
                |r| r.get(0),
            )
            .map_err(|_| anyhow::anyhow!("accessDenied"))?;
        let db = Connection::open_with_flags(
            self.directory.parent().unwrap().join("inote.sqlite3"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )?;
        db.execute_batch("PRAGMA foreign_keys=ON")?;
        let mut session = Session {
            store: Store {
                db,
                directory: self.directory.clone(),
                active: None,
            },
            id,
            digest,
            session_id: Uuid::new_v4().to_string(),
        };
        let access = session.access()?;
        ensure!(
            session.store.active_profile()? == self.active_profile()?,
            "accessDenied"
        );
        Ok((session, access))
    }
    pub(super) fn inspect_action(&self, id: &str) -> Result<Value> {
        let (connection, status, mut c) = self.action(id)?;
        let mut token = None;
        let old = c.before.clone();
        if matches!(status.as_str(), "pending" | "draft") {
            let (mut session, a) = self.reviewer(connection)?;
            session.prepare(&a, &mut c)?;
            token = Some(hash(&json!([id, c.before, a.policy]).to_string()));
        }
        let (before, after) = c.comparison();
        Ok(json!({"before":before,"after":after,"changed":old!=c.before,"token":token}))
    }
    pub(super) fn decide_action(
        &self,
        id: &str,
        approve: bool,
        token: Option<String>,
    ) -> Result<Value> {
        let (connection, status, mut c) = self.action(id)?;
        ensure!(
            matches!(status.as_str(), "pending" | "draft"),
            "externalConflict"
        );
        let state = if approve {
            let (mut session, a) = self.reviewer(connection)?;
            session.prepare(&a, &mut c)?;
            ensure!(
                token == Some(hash(&json!([id, c.before, a.policy]).to_string())),
                "externalConflict"
            );
            session.write_change(&a, &mut c)?;
            "approved"
        } else {
            "rejected"
        };
        // Undo follows publication order, even when requests are approved out of order.
        self.db.execute(
            "UPDATE mcp_actions SET status=?,detail=?,target=?,at=unixepoch(),
             rowid=(SELECT max(rowid)+1 FROM mcp_actions) WHERE profile=? AND id=?",
            params![
                state,
                serde_json::to_string(&c)?,
                c.target(),
                self.active_profile()?,
                id
            ],
        )?;
        Ok(json!({"status":state}))
    }
    pub(super) fn undo_actions(&self, ids: Vec<String>, token: Option<String>) -> Result<Value> {
        ensure!(!ids.is_empty(), "invalidArguments");
        let mut ordered = vec![];
        let p = self.active_profile()?;
        let mut changes = vec![];
        let mut shadow = BTreeMap::new();
        let mut removed = BTreeSet::new();
        for id in &ids {
            let seq: i64 = self.db.query_row(
                "SELECT rowid FROM mcp_actions WHERE id=? AND profile=?",
                params![id, p],
                |r| r.get(0),
            )?;
            ordered.push((seq, id));
        }
        ordered.sort_by(|a, b| b.cmp(a));
        ordered.dedup();
        let mut previews = vec![];
        for (_, id) in ordered {
            let (connection, status, c) = self.action(id)?;
            ensure!(
                matches!(status.as_str(), "applied" | "approved"),
                "externalConflict"
            );
            let (mut session, a) = self.reviewer(connection.clone())?;
            session.check_undo(&a, &c)?;
            let key = c.object_key(true)?;
            let mut actual = match shadow.remove(&key) {
                Some(row) => row,
                None => session.state(&a, &c, true)?,
            };
            if c.op == "create_folder" {
                // The folder must be empty after undoing its selected children.
                // Check the disk too, including files outside the document catalog.
                let folder = string(&c.after, "folder")?;
                let dir = files::directory(&self.directory.join(p), Some(folder))?;
                for entry in fs::read_dir(dir)? {
                    ensure!(removed.contains(&entry?.path()), "externalConflict");
                }
                ensure!(actual.is_object(), "externalConflict");
                actual["tree"] = c.after["tree"].clone();
                removed.insert(self.directory.join(p).join(folder));
            } else if c.op == "create_document" {
                removed.insert(
                    self.directory
                        .join(p)
                        .join(string(&c.args, "folder")?)
                        .join(string(&c.args, "name")?),
                );
            }
            ensure!(actual == c.after, "externalConflict");
            shadow.insert(c.object_key(false)?, c.before.clone());
            let (before, after) = c.comparison();
            previews.push(json!({"target":c.target(),"before":after,"after":before}));
            changes.push((id, connection, c));
        }
        let stamp = hash(&json!([ids, previews]).to_string());
        if let Some(confirmation) = token {
            ensure!(stamp == confirmation, "externalConflict");
            for (id, connection, c) in changes {
                let (mut session, a) = self.reviewer(connection)?;
                session.check_undo(&a, &c)?;
                ensure!(session.state(&a, &c, true)? == c.after, "externalConflict");
                session.revert(&a, &c)?;
                self.bump(p, true)?;
                self.db.execute(
                    "UPDATE mcp_actions SET status='undone' WHERE profile=? AND id=?",
                    params![p, id],
                )?;
            }
        }
        Ok(json!({"token":stamp,"changes":previews}))
    }
}
impl Session {
    fn check_undo(&self, a: &Access, c: &Change) -> Result<()> {
        let act = c.act()?;
        if c.file {
            let folder = c.args["folder"].as_str().unwrap_or_default();
            let name = if c.op.ends_with("_folder") {
                None
            } else {
                c.args["name"].as_str()
            };
            ensure!(a.allowed(folder, name, act), "accessDenied");
            if let Some(id) = &c.trash {
                ensure!(
                    self.store.db.query_row(
                        "SELECT EXISTS(SELECT 1 FROM trash WHERE profile=? AND id=?)",
                        params![self.store.active_profile()?, id],
                        |r| r.get::<_, bool>(0)
                    )?,
                    "missingFile"
                );
            }
            if c.op == "create_folder" {
                self.check_branch(a, string(&c.after, "folder")?, None, act)?;
            }
            if let Some(destination) = c.args["destination"].as_str() {
                ensure!(
                    a.allowed(
                        destination,
                        c.args["to"].as_str().filter(|_| name.is_some()),
                        Edit
                    ),
                    "accessDenied"
                );
            }
        } else if c.op.ends_with("_record") {
            ensure!(
                a.kinds(act).contains(&string(&c.args, "kind")?),
                "accessDenied"
            );
        } else {
            ensure!(
                a.section(if c.op.ends_with("_calendar_event") {
                    "calendar"
                } else {
                    "profile"
                })
                .allows(act),
                "accessDenied"
            );
        }
        Ok(())
    }
    fn revert(&mut self, a: &Access, c: &Change) -> Result<()> {
        let v = &c.args;
        let folder = v["folder"].as_str().unwrap_or_default();
        let id = &c.target_id;
        if let Some(trash) = &c.trash {
            self.store.restore_trash(trash, None, false)?;
            return Ok(());
        }
        match c.op.as_str() {
            "create_document" => {
                self.store.discard(folder, Some(string(v, "name")?))?;
            }
            "create_folder" => {
                self.store.discard(string(&c.after, "folder")?, None)?;
            }
            "move_document" => {
                let inverse = json!({"folder":v["destination"],"name":v["to"],"destination":folder,"to":v["name"]});
                self.workspace(a, &c.op, Edit, &inverse, false)?;
            }
            "move_folder" => {
                let (parent, name) = folder.rsplit_once('/').unwrap_or(("", folder));
                self.workspace(
                    a,
                    &c.op,
                    Edit,
                    &json!({"folder":c.after["folder"],"destination":parent,"to":name}),
                    false,
                )?;
            }
            "update_folder" => {
                if v["value"]["pinned"].is_boolean() {
                    self.execute(Request::SetFolderPinned {
                        folder: folder.into(),
                        pinned: c.before["pinned"].as_bool().unwrap_or(false),
                    })?;
                } else {
                    self.store.db.execute(
                        "UPDATE items SET preferences=? WHERE profile=? AND folder=? AND name=''",
                        params![
                            c.before["preferences"].as_str(),
                            self.store.active_profile()?,
                            folder
                        ],
                    )?;
                }
            }
            "update_document" | "patch_document" | "edit_task" => {
                self.execute(Request::SaveDraft {
                    folder: folder.into(),
                    name: string(v, "name")?.into(),
                    version: string(&c.after, "version")?.into(),
                    content: string(&c.before, "content")?.into(),
                })?;
            }
            "create_record" | "update_record" | "delete_record" => {
                let tx = self.store.db.unchecked_transaction()?;
                let kind = string(v, "kind")?;
                if c.before.is_null() {
                    self.store.delete_record(kind, id)?;
                } else {
                    self.store.save_record(kind, c.before["row"].clone())?;
                    if c.op == "delete_record" {
                        for child in c.before["children"].as_array().into_iter().flatten() {
                            self.store.write_record(
                                string(child, "kind")?,
                                child["row"].clone(),
                                true,
                            )?;
                        }
                    }
                }
                tx.commit()?;
            }
            "create_calendar_event" => {
                self.store.delete_event(id)?;
            }
            "delete_calendar_event" | "update_calendar_event" => {
                if id.contains('@') {
                    self.store.save_record("calendar_rules", c.before.clone())?;
                } else {
                    let tx = self.store.db.unchecked_transaction()?;
                    if !c.after.is_null() {
                        self.store.delete_event(id)?;
                    }
                    self.store
                        .write_event(id, serde_json::from_value(c.before.clone())?, false)?;
                    tx.commit()?;
                }
            }
            "update_profile" | "delete_avatar" => {
                if c.op == "delete_avatar" || v["value"].get("avatar").is_some() {
                    self.store
                        .set_avatar(c.before["avatar"].as_str().map(str::to_owned))?;
                } else {
                    self.store.set_tool_layout(
                        &serde_json::from_value::<Vec<String>>(c.before["toolOrder"].clone())?,
                        &serde_json::from_value::<Vec<String>>(c.before["favoriteTools"].clone())?,
                    )?;
                }
            }
            _ => bail!("unknownOperation"),
        }
        Ok(())
    }
}
