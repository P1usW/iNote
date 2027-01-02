use super::*;

const SOURCES: [(&str, &str); 3] = [
    ("diary_entries", "diary"),
    ("contacts", "contacts"),
    ("calendar_events", "calendar"),
];

pub(super) fn init(db: &Connection) -> Result<()> {
    let tx = db.unchecked_transaction()?;
    tx.execute_batch("CREATE VIRTUAL TABLE IF NOT EXISTS system_search USING fts5(title, body, path, tokenize='trigram');
    CREATE TABLE IF NOT EXISTS search_keys(
      id INTEGER PRIMARY KEY, profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
      kind TEXT NOT NULL, uid TEXT NOT NULL, source TEXT NOT NULL, folder TEXT NOT NULL,
      extension TEXT NOT NULL, card INTEGER, date TEXT, page INTEGER);
    CREATE INDEX IF NOT EXISTS search_owner ON search_keys(profile,kind,uid);
    CREATE TRIGGER IF NOT EXISTS remove_hit AFTER DELETE ON search_keys BEGIN
      DELETE FROM system_search WHERE rowid=OLD.id; END;
    CREATE TABLE IF NOT EXISTS search_queue(
      profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE, kind TEXT, uid TEXT, PRIMARY KEY(profile,kind,uid));")?;
    if !tx
        .prepare("SELECT * FROM search_keys")?
        .column_names()
        .contains(&"page")
    {
        tx.execute("ALTER TABLE search_keys ADD COLUMN page INTEGER", [])?;
    }

    for (table, kind) in SOURCES.into_iter().chain([("items", "file")]) {
        let id = if table == "items" { "uid" } else { "id" };
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='trigger' AND name=?)",
            [format!("index_{kind}_insert")],
            |r| r.get(0),
        )?;
        if exists {
            continue;
        }
        // The queue is shared with MCP and survives a restart halfway through indexing.
        tx.execute_batch(&format!("
        INSERT OR IGNORE INTO search_queue SELECT profile,'{kind}',{id} FROM {table} WHERE {id} IS NOT NULL;
        CREATE TRIGGER index_{kind}_insert AFTER INSERT ON {table} WHEN NEW.{id} IS NOT NULL BEGIN
            INSERT INTO search_queue VALUES(NEW.profile,'{kind}',NEW.{id}) ON CONFLICT DO NOTHING; END;
        CREATE TRIGGER index_{kind}_update AFTER UPDATE ON {table}
            WHEN NEW.{id} IS NOT NULL {} BEGIN
            DELETE FROM search_keys WHERE profile=OLD.profile AND kind='{kind}' AND uid=OLD.{id};
            INSERT INTO search_queue VALUES(NEW.profile,'{kind}',NEW.{id}) ON CONFLICT DO NOTHING; END;
        CREATE TRIGGER index_{kind}_delete AFTER DELETE ON {table} BEGIN
            DELETE FROM search_keys WHERE profile=OLD.profile AND kind='{kind}' AND uid=OLD.{id};
            DELETE FROM search_queue WHERE profile=OLD.profile AND kind='{kind}' AND uid=OLD.{id}; END;",
            if table=="items"{"AND (OLD.uid IS NOT NEW.uid OR OLD.folder!=NEW.folder OR OLD.name!=NEW.name)"}else{""}))?;
    }
    tx.commit()?;
    Ok(())
}

pub(super) fn dirty(db: &Connection, p: &str, folder: &str, name: &str) -> Result<()> {
    db.execute("INSERT OR IGNORE INTO search_queue SELECT profile,'file',uid FROM items WHERE profile=? AND folder=? AND name=?",params![p,folder,name])?;
    Ok(())
}

pub(super) fn reset_personal(db: &Connection, p: &str) -> Result<()> {
    db.execute(
        "DELETE FROM search_keys WHERE profile=? AND kind!='file'",
        [p],
    )?;
    for (table, kind) in SOURCES {
        db.execute(&format!("INSERT OR IGNORE INTO search_queue SELECT profile,'{kind}',id FROM {table} WHERE profile=?"),[p])?;
    }
    Ok(())
}

fn collect(v: &Value, text: &mut Vec<String>) {
    match v {
        Value::Array(values) => {
            for row in values {
                collect(row, text);
            }
        }
        Value::Object(map) => {
            for (k, value) in map {
                if k == "rows"
                    && value
                        .as_array()
                        .is_some_and(|rows| rows.first().is_some_and(Value::is_array))
                {
                    for row in value.as_array().into_iter().flatten() {
                        text.extend(
                            row.as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(Value::as_str)
                                .map(str::to_owned),
                        );
                    }
                } else if k == "cells" {
                    if let Some(fields) = value.as_object() {
                        text.extend(fields.values().filter_map(Value::as_str).map(str::to_owned));
                    }
                } else if matches!(
                    k.as_str(),
                    "text"
                        | "title"
                        | "description"
                        | "label"
                        | "name"
                        | "notes"
                        | "comment"
                        | "default"
                        | "formula"
                        | "unit"
                        | "options"
                        | "type"
                ) {
                    if let Some(s) = value.as_str() {
                        text.push(s.into());
                    }
                } else if value.is_array()
                    && !matches!(k.as_str(), "activity" | "cards" | "backlog")
                {
                    collect(value, text);
                }
            }
        }
        _ => {}
    }
}

impl Store {
    fn index_one(&self, kind: &str, uid: &str, prefs: &Value) -> Result<()> {
        let p = self.active_profile()?;
        let mut path = String::new();
        let mut folder = String::new();
        let mut ext = "";
        let mut date = String::new();
        let mut rows: Vec<(&str, String, String, Option<i64>)> = vec![];
        self.db.execute(
            "DELETE FROM search_keys WHERE profile=? AND kind=? AND uid=?",
            params![p, kind, uid],
        )?;
        if kind == "file" {
            let Some((dir, name)) = self
                .db
                .query_row(
                    "SELECT folder,name FROM items WHERE profile=? AND uid=?",
                    params![p, uid],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()?
            else {
                return Ok(());
            };
            folder = dir;
            let root = self.directory.join(p);
            let Ok(file) =
                files::item_path(&root, &folder, (!name.is_empty()).then_some(name.as_str()))
            else {
                return Ok(());
            };
            if name.is_empty() {
                path = folder.clone();
                rows.push((
                    "folder",
                    files::basename(&folder).into(),
                    String::new(),
                    None,
                ));
            } else {
                ext = files::suffix(&name)?;
                path = format!("{folder}/{name}");
                let raw = fs::read_to_string(file).unwrap_or_default();
                let mut text = vec![];
                if matches!(ext, files::MARKDOWN | files::SEQUENCE) {
                    text.push(raw);
                } else if let Ok(doc) = serde_json::from_str::<Value>(&raw) {
                    if ext == files::PDF {
                        let mut pages: Vec<_> = doc["pages"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|page| page["text"].as_str().unwrap_or_default().to_owned())
                            .collect();
                        for (key, field) in [("bookmarks", "name"), ("marks", "comment")] {
                            for mark in doc[key].as_array().into_iter().flatten() {
                                if let Some(page) = mark["page"]
                                    .as_u64()
                                    .and_then(|n| n.checked_sub(1))
                                    .and_then(|i| pages.get_mut(i as usize))
                                {
                                    page.push('\n');
                                    page.push_str(mark[field].as_str().unwrap_or_default());
                                }
                            }
                        }

                        // Keep title/path on the document hit only, even for long books.
                        for (i, body) in pages.into_iter().enumerate() {
                            if !body.trim().is_empty() {
                                self.db.prepare_cached(
                                    "INSERT INTO search_keys(profile,kind,uid,source,folder,extension,page,date)
                                     VALUES(?,?,?,'document',?,?,?,'')"
                                )?.execute(params![p,kind,uid,folder,ext,i+1])?;
                                self.db.prepare_cached(
                                    "INSERT INTO system_search(rowid,title,body,path) VALUES(?,'',?,'')"
                                )?.execute(params![self.db.last_insert_rowid(),body])?;
                            }
                        }
                    } else {
                        collect(&doc, &mut text);
                    }
                    if ext == files::BOARD {
                        for card in doc["columns"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .flat_map(|column| column["cards"].as_array().into_iter().flatten())
                            .chain(doc["backlog"].as_array().into_iter().flatten())
                        {
                            rows.push((
                                "task",
                                card["title"].as_str().unwrap_or_default().into(),
                                card["description"].as_str().unwrap_or_default().into(),
                                card["number"].as_i64(),
                            ));
                        }
                    }
                }
                rows.push(("document", name, text.join("\n"), None));
            }
        } else if prefs[kind] != false {
            let Some((table, _)) = SOURCES.iter().find(|(_, k)| *k == kind) else {
                bail!("unknownTool")
            };
            let fields = if kind == "calendar" {
                "json_object('title',title,'body',description,'start',start)"
            } else {
                "data"
            };
            let Some(raw) = self
                .db
                .query_row(
                    &format!("SELECT {fields} FROM {table} WHERE profile=? AND id=?"),
                    params![p, uid],
                    |r| r.get::<_, String>(0),
                )
                .optional()?
            else {
                return Ok(());
            };
            let row: Value = serde_json::from_str(&raw)?;
            let field = |k: &str| row[k].as_str().unwrap_or_default();
            if kind == "contacts" {
                let body = [
                    "phone", "email", "company", "job", "birthday", "address", "notes",
                ]
                .map(field)
                .join("\n");
                rows.push((
                    kind,
                    format!("{} {}", field("name"), field("surname")),
                    body,
                    None,
                ));
            } else {
                date = if kind == "calendar" {
                    field("start").into()
                } else {
                    uid.into()
                };
                path = date.clone();
                let mut body = field("body").to_owned();
                if kind == "diary" {
                    for v in std::iter::once(field("comment"))
                        .chain(
                            row["tags"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(Value::as_str),
                        )
                        .chain(
                            row["photos"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|p| p["caption"].as_str()),
                        )
                    {
                        body.push('\n');
                        body.push_str(v);
                    }
                }
                rows.push((kind, field("title").into(), body, None));
            }
        }
        for (src, title, body, card) in rows {
            self.db.execute("INSERT INTO search_keys(profile,kind,uid,source,folder,extension,card,date) VALUES(?,?,?,?,?,?,?,?)",params![p,kind,uid,src,folder,ext,card,date])?;
            self.db.execute(
                "INSERT INTO system_search(rowid,title,body,path) VALUES(?,?,?,?)",
                params![self.db.last_insert_rowid(), title, body, path],
            )?;
        }
        Ok(())
    }

    pub(super) fn index_batch(&self) -> Result<Value> {
        let p = self.active_profile()?;
        let prefs = self.local_state_value("preferences")?;
        let mut stmt = self
            .db
            .prepare("SELECT kind,uid FROM search_queue WHERE profile=? LIMIT 24")?;
        let rows = stmt
            .query_map([p], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let tx = self.db.unchecked_transaction()?;
        for (kind, uid) in &rows {
            self.index_one(kind, uid, &prefs)?;
            tx.execute(
                "DELETE FROM search_queue WHERE profile=? AND kind=? AND uid=?",
                params![p, kind, uid],
            )?;
        }
        tx.commit()?;
        Ok(json!(rows.len() == 24))
    }

    pub(super) fn search(
        &self,
        query: &str,
        source: &str,
        folder: &str,
        extension: &str,
    ) -> Result<Value> {
        let q = query.trim();
        ensure!(!q.is_empty() && q.len() <= 2048, "invalidName");
        let p = self.active_profile()?;
        let short = q.chars().count() < 3;
        let filter = if short {
            ""
        } else {
            "AND system_search MATCH ?5 ORDER BY bm25(system_search,8,2,4) LIMIT 100"
        };
        let excerpt = if short {
            "body"
        } else {
            "snippet(system_search,1,'','','…',48)"
        };
        let mut stmt=self.db.prepare(&format!("SELECT source,uid,card,date,title,path,{excerpt},page,folder,
            CASE WHEN page IS NOT NULL THEN (SELECT name FROM items i WHERE i.profile=k.profile AND i.uid=k.uid) END FROM search_keys k
            JOIN system_search s ON s.rowid=k.id WHERE profile=?1 AND (?2='' OR source=?2)
            AND (?3='' OR folder=?3 OR substr(folder,1,length(?3)+1)=?3||'/') AND (?4='' OR extension=?4)
            AND NOT EXISTS(SELECT 1 FROM search_queue q WHERE q.profile=k.profile AND q.kind=k.kind AND q.uid=k.uid) {filter}"))?;
        let term = format!("\"{}\"", q.replace('"', "\"\""));
        let args = params![p, source, folder, extension, term];
        let mut rows = stmt.query(if short { &args[..4] } else { args })?;
        let mut result = vec![];
        let needle = q.to_lowercase();
        if (source.is_empty() || source == "calendar")
            && folder.is_empty()
            && extension.is_empty()
            && self.local_state_value("preferences")?["calendar"] != false
        {
            for row in self.series_index(false)?.as_array().unwrap() {
                if format!("{} {}", row["title"], row["description"])
                    .to_lowercase()
                    .contains(&needle)
                {
                    result.push(json!({"source":"calendar","uid":row["id"],"date":row["start"],"title":row["title"],"snippet":row["description"],"path":row["start"],"folder":"","extension":""}));
                    if result.len() == 100 {
                        return Ok(json!(result));
                    }
                }
            }
        }
        while let Some(r) = rows.next()? {
            let mut title = r.get::<_, String>(4)?;
            let mut path = r.get::<_, String>(5)?;
            let body = r.get::<_, String>(6)?;
            let lower = body.to_lowercase();
            let found = lower.find(&needle);
            if short
                && found.is_none()
                && !title.to_lowercase().contains(&needle)
                && !path.to_lowercase().contains(&needle)
            {
                continue;
            }
            let offset = found.map_or(0, |i| lower[..i].chars().count().saturating_sub(28));
            if let Some(name) = r.get::<_, Option<String>>(9)? {
                title = name;
                path = format!("{}/{title}", r.get::<_, String>(8)?);
            }
            result.push(json!({"source":r.get::<_,String>(0)?,"uid":r.get::<_,String>(1)?,"card":r.get::<_,Option<i64>>(2)?,"page":r.get::<_,Option<i64>>(7)?,
                "date":r.get::<_,String>(3)?,"title":title,"path":path,"snippet":body.chars().skip(offset).take(160).collect::<String>()}));
            if result.len() == 100 {
                break;
            }
        }
        Ok(json!(result))
    }
}
