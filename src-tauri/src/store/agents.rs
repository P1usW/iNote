use super::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use subtle::ConstantTimeEq;

mod config;
mod data;
mod review;
#[cfg(test)]
mod tests;
mod tools;
mod workspace;

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch("BEGIN IMMEDIATE;
      CREATE TABLE IF NOT EXISTS mcp_state(
        profile TEXT PRIMARY KEY REFERENCES profiles(id) ON DELETE CASCADE,
        enabled INTEGER NOT NULL DEFAULT 0,revision INTEGER NOT NULL DEFAULT 0,external INTEGER NOT NULL DEFAULT 0);
      CREATE TABLE IF NOT EXISTS mcp_connections(
        id TEXT PRIMARY KEY,profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        name TEXT NOT NULL,client TEXT NOT NULL,token_hash TEXT NOT NULL,policy TEXT NOT NULL,
        enabled INTEGER NOT NULL DEFAULT 1,managed INTEGER NOT NULL DEFAULT 0,
        created INTEGER NOT NULL DEFAULT(unixepoch()),last_used INTEGER,seen INTEGER);
      CREATE TABLE IF NOT EXISTS mcp_log(
        profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        at INTEGER NOT NULL DEFAULT(unixepoch()),agent TEXT NOT NULL,operation TEXT NOT NULL,
        target TEXT NOT NULL,success INTEGER NOT NULL);
      CREATE INDEX IF NOT EXISTS mcp_history ON mcp_log(profile,at);
      CREATE TABLE IF NOT EXISTS mcp_update(until_time INTEGER);
      UPDATE items SET uid=lower(hex(randomblob(16))) WHERE uid IS NULL AND name='';
      CREATE TRIGGER IF NOT EXISTS folder_identity AFTER INSERT ON items WHEN NEW.name='' AND NEW.uid IS NULL
          BEGIN UPDATE items SET uid=lower(hex(randomblob(16))) WHERE rowid=NEW.rowid; END;
      COMMIT;")?;
    review::init(db)
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Mode {
    #[default]
    None,
    Read,
    Add,
    Edit,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Grant {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expires: Option<i64>,
    mode: Mode,
    #[serde(default)]
    delete: bool,
    #[serde(default)]
    formats: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    approvals: Vec<String>,
    sections: BTreeMap<String, Grant>,
    folders: BTreeMap<String, Grant>,
}

#[derive(PartialEq, Eq, Copy, Clone)]
enum Action {
    Read,
    Add,
    Edit,
    Delete,
}

impl Grant {
    fn allows(&self, act: Action) -> bool {
        match act {
            Action::Read => matches!(self.mode, Mode::Read | Mode::Edit),
            Action::Add => matches!(self.mode, Mode::Add | Mode::Edit),
            Action::Edit => self.mode == Mode::Edit,
            Action::Delete => self.mode == Mode::Edit && self.delete,
        }
    }
}

fn hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Manage {
    Status,
    Review {
        id: String,
    },
    Decide {
        id: String,
        approve: bool,
        token: Option<String>,
    },
    Undo {
        ids: Vec<String>,
        token: Option<String>,
    },
    ClearHistory,
    Enable {
        enabled: bool,
    },
    Create {
        name: String,
        client: String,
        policy: Policy,
        automatic: bool,
    },
    Change {
        id: String,
        name: String,
        policy: Policy,
    },
    Toggle {
        id: String,
        enabled: bool,
    },
    Rotate {
        id: String,
        automatic: bool,
    },
    Revoke {
        id: String,
        cleanup: bool,
    },
    PrepareUpdate,
    CancelUpdate,
}

fn validate_name(name: &str) -> Result<()> {
    ensure!(
        !name.trim().is_empty() && name.len() <= 150 && !name.chars().any(char::is_control),
        "invalidName"
    );
    Ok(())
}

impl Store {
    fn agent_status(&self, profile: &str) -> Result<Value> {
        let enabled: bool = self.db.query_row(
            "SELECT COALESCE((SELECT enabled FROM mcp_state WHERE profile=?),0)",
            [profile],
            |r| r.get(0),
        )?;
        let mut stmt=self.db.prepare("SELECT id,name,client,policy,enabled,managed,last_used,seen>=unixepoch()-6 FROM mcp_connections WHERE profile=? ORDER BY created,rowid")?;
        let mut connections = Vec::new();
        let mut rows = stmt.query([profile])?;
        while let Some(row) = rows.next()? {
            let policy: Policy = serde_json::from_str(&row.get::<_, String>(3)?)?;
            connections.push(
                json!({"id":row.get::<_,String>(0)?,"name":row.get::<_,String>(1)?,
                "client":row.get::<_,String>(2)?,"policy":policy,"enabled":row.get::<_,bool>(4)?,
                "managed":row.get::<_,bool>(5)?,"lastUsed":row.get::<_,Option<i64>>(6)?,
                "connected":row.get::<_,Option<bool>>(7)?.unwrap_or(false)}),
            );
        }
        let mut stmt=self.db.prepare("SELECT at,agent,operation,target,success FROM mcp_log WHERE profile=? ORDER BY rowid DESC LIMIT 100")?;
        let history=stmt.query_map([profile],|r|Ok(json!({"at":r.get::<_,i64>(0)?,"agent":r.get::<_,String>(1)?,"operation":r.get::<_,String>(2)?,"target":r.get::<_,String>(3)?,"success":r.get::<_,bool>(4)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let actions = self.action_list()?;
        let (exe, args) = config::command()?;
        let paths = ["codex", "claudeCode", "claudeDesktop"]
            .into_iter()
            .map(|k| (k, config::path(k).ok()))
            .collect::<BTreeMap<_, _>>();
        Ok(
            json!({"enabled":enabled,"connections":connections,"actions":actions,"history":history,"command":exe,"args":args,"paths":paths,"available":exe.is_file()}),
        )
    }

    fn validate_policy(&self, p: &str, policy: &Policy) -> Result<()> {
        for uid in policy.folders.keys().filter(|s| *s != "*") {
            ensure!(
                self.db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM items WHERE profile=? AND name='' AND uid=?)",
                    params![p, uid],
                    |r| r.get::<_, bool>(0)
                )?,
                "invalidPath"
            );
        }
        for g in policy.folders.values() {
            ensure!(
                !g.formats.is_empty()
                    && g.formats
                        .iter()
                        .all(|ext| files::suffix(&format!("x{ext}")).is_ok_and(|s| s == ext)),
                "unknownFormat"
            );
        }
        Ok(())
    }

    pub(super) fn manage_agents(&self, action: Value) -> Result<Value> {
        let op = serde_json::from_value::<Manage>(action)?;
        if matches!(op, Manage::PrepareUpdate | Manage::CancelUpdate) {
            self.db.execute("DELETE FROM mcp_update", [])?;
            if matches!(op, Manage::PrepareUpdate) {
                self.db
                    .execute("INSERT INTO mcp_update VALUES(unixepoch()+120)", [])?;
            }
            return Ok(Value::Null);
        }
        let p = self.active_profile()?;
        let find = |id: &str| {
            self.db.query_row(
                "SELECT client,token_hash,managed FROM mcp_connections WHERE id=? AND profile=?",
                params![id, p],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, bool>(2)?,
                    ))
                },
            )
        };
        let issue = |id: &str,
                     client: &str,
                     old: Option<&str>,
                     automatic: bool|
         -> Result<(String, Value)> {
            ensure!(
                matches!(client, "codex" | "claudeCode" | "claudeDesktop" | "other"),
                "clientConfig"
            );
            let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
            let entry = config::entry(id, &token)?;
            if automatic {
                ensure!(config::command()?.0.is_file(), "serverMissing");
                config::install(&config::path(client)?, client, id, old, Some(&entry))
                    .map_err(|_| anyhow::anyhow!("clientConfig"))?;
            }
            let snippet = if automatic {
                Value::Null
            } else {
                json!(config::merge(client, "", id, None, Some(&entry))?)
            };
            Ok((hash(&token), snippet))
        };

        match op {
            Manage::Status => return self.agent_status(p),
            Manage::Review { id } => return self.inspect_action(&id),
            Manage::Decide { id, approve, token } => {
                return self.decide_action(&id, approve, token)
            }
            Manage::Undo { ids, token } => return self.undo_actions(ids, token),
            Manage::ClearHistory => {
                self.db.execute(
                    "DELETE FROM mcp_actions WHERE profile=? AND status NOT IN ('pending','draft')",
                    [p],
                )?;
                self.db
                    .execute("DELETE FROM mcp_log WHERE profile=?", [p])?;
            }
            Manage::Enable { enabled } => {
                self.db.execute("INSERT INTO mcp_state(profile,enabled) VALUES(?,?) ON CONFLICT(profile) DO UPDATE SET enabled=excluded.enabled",params![p,enabled])?;
            }
            Manage::Create {
                name,
                client,
                policy,
                automatic,
            } => {
                validate_name(&name)?;
                self.validate_policy(p, &policy)?;
                let id = Uuid::new_v4().simple().to_string();
                let (digest, snippet) = issue(&id, &client, None, automatic)?;
                self.db.execute("INSERT INTO mcp_connections(id,profile,name,client,token_hash,policy,managed) VALUES(?,?,?,?,?,?,?)",params![id,p,name,client,digest,serde_json::to_string(&policy)?,automatic])?;
                return Ok(json!({"id":id,"snippet":snippet}));
            }
            Manage::Change { id, name, policy } => {
                validate_name(&name)?;
                self.validate_policy(p, &policy)?;
                ensure!(
                    self.db.execute(
                        "UPDATE mcp_connections SET name=?,policy=? WHERE id=? AND profile=?",
                        params![name, serde_json::to_string(&policy)?, id, p]
                    )? == 1,
                    "accessDenied"
                );
            }
            Manage::Toggle { id, enabled } => {
                ensure!(
                    self.db.execute(
                        "UPDATE mcp_connections SET enabled=?,seen=NULL WHERE id=? AND profile=?",
                        params![enabled, id, p]
                    )? == 1,
                    "accessDenied"
                );
            }
            Manage::Rotate { id, automatic } => {
                let (client, old, _) = find(&id)?;
                let (digest, snippet) = issue(&id, &client, Some(&old), automatic)?;
                self.db.execute("UPDATE mcp_connections SET token_hash=?,managed=?,seen=NULL WHERE id=? AND profile=?",params![digest,automatic,id,p])?;
                return Ok(json!({"id":id,"snippet":snippet}));
            }
            Manage::Revoke { id, cleanup } => {
                let (client, old, managed) = find(&id)?;
                self.db.execute(
                    "DELETE FROM mcp_connections WHERE id=? AND profile=?",
                    params![id, p],
                )?;
                if cleanup && managed {
                    config::install(&config::path(&client)?, &client, &id, Some(&old), None)
                        .map_err(|_| anyhow::anyhow!("cleanupFailed"))?;
                }
            }
            _ => unreachable!(),
        }
        Ok(Value::Null)
    }
}

pub struct Session {
    store: Store,
    id: String,
    digest: String,
    session_id: String,
}

struct Access {
    name: String,
    policy: Policy,
    roots: BTreeMap<String, Grant>,
    revision: String,
}

impl Session {
    pub fn connect(path: PathBuf, id: String, token: &str) -> Result<Self> {
        ensure!(
            token.len() == 64 && path.join("inote.sqlite3").is_file(),
            "accessDenied"
        );
        let _lock = versions::lock(&path)?;
        let db = Connection::open_with_flags(
            path.join("inote.sqlite3"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )?;
        db.execute_batch("PRAGMA foreign_keys=ON;")?;
        let store = Store {
            db,
            directory: path.join("profiles"),
            active: None,
        };
        let mut session = Self {
            store,
            id,
            digest: hash(token),
            session_id: Uuid::new_v4().to_string(),
        };
        session.access()?;
        // A standalone MCP server can start before the upgraded desktop app.
        review::init(&session.store.db)?;
        super::records::init(&session.store.db)?;
        super::transfer::init(&session.store.db)?;
        super::system::init(&session.store.db)?;
        session.store.recover()?;
        Ok(session)
    }

    fn access(&mut self) -> Result<Access> {
        let db = &self.store.db;
        let (profile,name,digest,raw,rev)=db.query_row("SELECT c.profile,c.name,c.token_hash,c.policy,s.revision FROM mcp_connections c JOIN mcp_state s ON c.profile=s.profile WHERE c.id=? AND c.enabled=1 AND s.enabled=1 AND NOT EXISTS(SELECT 1 FROM mcp_update WHERE until_time>unixepoch())",[&self.id],|r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,i64>(4)?))).map_err(|_|anyhow::anyhow!("accessDenied"))?;
        ensure!(
            bool::from(digest.as_bytes().ct_eq(self.digest.as_bytes())),
            "accessDenied"
        );
        let mut policy: Policy = serde_json::from_str(&raw)?;
        let now: i64 = db.query_row("SELECT unixepoch()*1000", [], |r| r.get(0))?;
        for grant in policy
            .sections
            .values_mut()
            .chain(policy.folders.values_mut())
        {
            if grant.expires.is_some_and(|t| t <= now) {
                grant.mode = Mode::None;
                grant.delete = false;
            }
        }
        let mut roots = BTreeMap::new();
        for (uid, g) in &policy.folders {
            let path = if uid == "*" {
                Some(String::new())
            } else {
                db.query_row(
                    "SELECT folder FROM items WHERE profile=? AND uid=? AND name=''",
                    params![profile, uid],
                    |r| r.get(0),
                )
                .optional()?
            };
            if let Some(path) = path {
                roots.insert(path, g.clone());
            }
        }
        self.store.active = Some(profile);
        Ok(Access {
            name,
            policy,
            roots,
            revision: hash(&format!("{}:{rev}", self.id)),
        })
    }

    pub fn heartbeat(&mut self) -> Result<String> {
        let _guard = self.store.lock()?;
        let access = self.access()?;
        self.store.db.execute(
            "UPDATE mcp_connections SET seen=unixepoch() WHERE id=?",
            [&self.id],
        )?;
        Ok(hash(&serde_json::to_string(&(
            &access.policy,
            &access.roots,
        ))?))
    }
}
