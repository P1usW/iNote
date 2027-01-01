use super::tools::{page, string};
use super::*;
use Action::*;

pub(super) fn area(kind: &str) -> &'static str {
    match kind {
        "diary_entries" => "diary",
        "finance_transactions" | "finance_settings" | "finance_categories" => "finance",
        "language_cards" | "language_decks" => "cards",
        "typing_texts" | "typing_results" | "typing_preferences" => "typing",
        "http_collections" | "http_environments" | "http_variables" | "http_requests" => "http",
        "time_projects" | "time_entries" | "active_time" => "timeTracking",
        "library_items" => "library",
        "today_preferences" => "today",
        "timer_preferences" => "timer",
        "contacts" => "contacts",
        _ => "",
    }
}

fn singleton(kind: &str) -> Option<&'static str> {
    match kind {
        "finance_settings" => Some("settings"),
        "timer_preferences" | "today_preferences" | "typing_preferences" => Some("prefs"),
        _ => None,
    }
}

fn template(kind: &str) -> Result<Value> {
    Ok(match kind {
        "contacts" => {
            json!({"name":"","surname":"","phone":"","email":"","company":"","job":"","birthday":"","address":"","notes":""})
        }
        "diary_entries" => json!({"title":"","mood":0,"body":"","comment":"","tags":[]}),
        "time_projects" => json!({"name":"","color":"#3f756b","archived":false}),
        "time_entries" | "active_time" => json!({"parent":"","start":0,"end":null,"notes":""}),
        "library_items" => {
            json!({"name":"","kind":"book","status":"planned","cover":"","creator":"","genre":"","year":"","details":"","review":"","rating":0,"from":"","to":"","progress":0,"total":0,"season":1})
        }
        "typing_texts" => json!({"name":"","lang":"en","body":""}),
        "typing_results" => {
            json!({"lang":"en","at":0,"speed":0,"accuracy":0,"seconds":0,"errors":{},"graph":[]})
        }
        "typing_preferences" => {
            json!({"lang":"en","mode":"duration","length":60,"count":25,"keys":true,"textRu":"","textEn":""})
        }
        "finance_categories" => json!({"name":"","icon":"💰","color":"#3f756b"}),
        "finance_transactions" => json!({"date":"","cents":0,"category":"other","notes":""}),
        "finance_settings" => json!({"currency":"RUB","opening":0}),
        "language_decks" => json!({"name":"","from":"","to":""}),
        "language_cards" => json!({"parent":"","front":"","back":""}),
        "timer_preferences" => {
            json!({"sound":true,"showTimer":true,"showWatch":true,"desktopTimer":true,"desktopWatch":true,"volume":0.45})
        }
        "today_preferences" => {
            json!({"auto":true,"order":["calendar","timeTracking","timer","recent","diary","finance","library","cards","typing"],"enabled":["calendar","timeTracking","timer","recent","diary"]})
        }
        "http_collections" | "http_environments" => json!({"name":""}),
        "http_variables" => json!({"parent":"","name":"","secret":false,"value":""}),
        "http_requests" => {
            json!({"parent":"","name":"","url":"","method":"GET","headers":[],"params":[],"fields":[],"mode":"none","body":"","timeout":30,"auth":"none","authRef":"","userRef":"","keyName":"X-API-Key"})
        }
        _ => bail!("unknownTool"),
    })
}

impl Access {
    pub(super) fn section(&self, s: &str) -> Grant {
        self.policy.sections.get(s).cloned().unwrap_or_default()
    }

    pub(super) fn kinds(&self, act: Action) -> Vec<&'static str> {
        records::TABLES
            .iter()
            .map(|(k, _)| *k)
            .chain(["active_time"])
            .filter(|k| {
                !area(k).is_empty()
                    && self.section(area(k)).allows(act)
                    && (*k != "active_time" || act == Read)
                    && (act != Add || singleton(k).is_none())
            })
            .collect()
    }

    pub(super) fn describe(&self, kind: &str) -> Result<Value> {
        if self
            .roots
            .values()
            .any(|g| g.mode != Mode::None && g.formats.iter().any(|ext| ext == kind))
        {
            if kind == files::PDF {
                return Ok(
                    json!({"suffix":kind,"structured":true,"example":workspace::example(kind)?,
                    "notes":"Import in iNote only. Original bytes are omitted. Pages are read-only. Edit bookmarks and marks using 1-based pages and fractional page rectangles."}),
                );
            }
            return Ok(
                json!({"suffix":kind,"example":workspace::example(kind)?,"structured":!matches!(kind,files::MARKDOWN|files::SEQUENCE)}),
            );
        }
        ensure!(
            self.kinds(Read).contains(&kind) || self.kinds(Add).contains(&kind),
            "accessDenied"
        );
        let id = if kind == "diary_entries" {
            "YYYY-MM-DD"
        } else {
            singleton(kind).unwrap_or("generated")
        };
        Ok(
            json!({"kind":kind,"id":id,"defaults":template(kind)?,"notes":"Dates YYYY-MM-DD. Monetary amounts in minor currency units, timestamps in Unix milliseconds. parent is the parent record ID. HTTP secrets must stay empty. Settings use update_record."}),
        )
    }
}

fn safe_records(kind: &str, mut rows: Value) -> Value {
    let Some(items) = rows.as_array_mut() else {
        return rows;
    };
    if kind == "today_preferences" {
        for row in items {
            if let Some(obj) = row.as_object_mut() {
                obj.remove("blocks");
                obj.remove("allBoards");
            }
        }
    } else if matches!(kind, "time_entries" | "active_time") {
        for row in items {
            if let Some(obj) = row.as_object_mut() {
                obj.remove("task");
            }
        }
    } else if kind == "diary_entries" {
        for row in items {
            if let Some(obj) = row.as_object_mut() {
                obj.remove("photos");
            }
        }
    } else if kind == "http_requests" {
        items.retain(crate::http_template::valid_template);
    } else if kind == "http_variables" {
        for row in items {
            if row["secret"] != false {
                row["value"] = json!("");
            }
        }
    }
    rows
}

impl Session {
    // Keep the single-event MCP contract independent of reminder delivery state.
    fn calendar_rows(&self, start: &str, end: &str) -> Result<Vec<Value>> {
        let Value::Array(mut rows) = self.store.list_events(start, end)? else {
            bail!("invalidEvent");
        };
        for event in &mut rows {
            if let Some(fields) = event.as_object_mut() {
                fields.remove("reminders");
                fields.remove("series");
                for key in ["original", "exception", "recurrence", "hasExceptions"] {
                    fields.remove(key);
                }
            }
        }
        Ok(rows)
    }

    pub(super) fn search_data(&self, a: &Access, q: &str) -> Result<Vec<Value>> {
        let mut hits = vec![];
        for kind in a.kinds(Read).into_iter().filter(|k| *k != "active_time") {
            for row in safe_records(kind, self.store.list_records(kind)?)
                .as_array()
                .unwrap()
            {
                if row.to_string().to_lowercase().contains(q) {
                    hits.push(json!({"kind":kind,"id":row["id"]}));
                }
            }
        }
        if a.section("calendar").allows(Read) {
            let mut list = self.store.event_rows("", &[])?;
            list.as_array_mut()
                .unwrap()
                .extend(self.store.series_index(false)?.as_array().unwrap().clone());
            for mut event in list.as_array().unwrap().iter().cloned() {
                event.as_object_mut().unwrap().retain(|k, _| {
                    matches!(
                        k.as_str(),
                        "id" | "start" | "end" | "allDay" | "color" | "description" | "title"
                    )
                });
                if event.to_string().to_lowercase().contains(q) {
                    hits.push(json!({"kind":"calendar","event":event}));
                }
            }
        }
        Ok(hits)
    }

    fn record(&self, a: &Access, act: Action, v: &Value) -> Result<Value> {
        let kind = string(v, "kind")?;
        ensure!(a.kinds(act).contains(&kind), "accessDenied");
        if act == Read {
            let query = v["query"].as_str().unwrap_or("").to_lowercase();
            let rows = safe_records(kind, self.store.list_records(kind)?);
            let filtered = rows
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| {
                    v["id"].as_str().is_none_or(|id| r["id"] == id)
                        && (query.is_empty() || r.to_string().to_lowercase().contains(&query))
                })
                .cloned()
                .collect();
            return Ok(page(v, filtered));
        }

        let value = &v["value"];
        let id = if act == Add {
            if kind == "diary_entries" {
                string(value, "id")?.to_owned()
            } else {
                ensure!(value.get("id").is_none(), "invalidArguments");
                Uuid::new_v4().to_string()
            }
        } else {
            string(v, "id")?.to_owned()
        };
        let table = records::table(kind)?;
        let p = self.store.active_profile()?;
        let existing: Option<String> = self
            .store
            .db
            .query_row(
                &format!("SELECT data FROM {table} WHERE profile=? AND id=?"),
                params![p, id],
                |row| row.get(0),
            )
            .optional()?;
        if act == Delete {
            self.store.delete_record(kind, &id)?;
            return Ok(json!({}));
        }
        if act == Add {
            ensure!(existing.is_none(), "alreadyExists");
        } else {
            ensure!(
                existing.is_some() || singleton(kind) == Some(&id),
                "missingFile"
            );
        }

        let defaults = template(kind)?;
        let mut row = match existing {
            Some(raw) => serde_json::from_str(&raw)?,
            None => defaults.clone(),
        };
        for (key, val) in value.as_object().unwrap() {
            if key == "id" {
                ensure!(*val == id, "invalidArguments");
                continue;
            }
            let sample = defaults
                .get(key)
                .ok_or_else(|| anyhow::anyhow!("invalidToolData"))?;
            ensure!(
                sample.is_null() || std::mem::discriminant(sample) == std::mem::discriminant(val),
                "invalidToolData"
            );
            row[key] = val.clone();
        }
        row["id"] = json!(id);

        if kind == "finance_transactions" {
            let category = string(&row, "category")?;
            ensure!(
                matches!(
                    category,
                    "food" | "transport" | "home" | "health" | "salary" | "other"
                ) || self.store.db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM finance_categories WHERE profile=? AND id=?)",
                    params![p, category],
                    |r| r.get::<_, bool>(0)
                )?,
                "invalidToolData"
            );
        }
        if kind == "http_requests" {
            for key in ["headers", "fields", "params"] {
                for pair in row[key]
                    .as_array()
                    .ok_or_else(|| anyhow::anyhow!("unsafeTemplate"))?
                {
                    ensure!(
                        pair["name"].is_string()
                            && pair["value"].is_string()
                            && pair["enabled"].is_boolean(),
                        "unsafeTemplate"
                    );
                }
            }
        }
        self.store.write_record(kind, row, act == Add)?;
        Ok(json!({"id":id}))
    }

    pub(super) fn data(&mut self, a: &Access, op: &str, act: Action, v: &Value) -> Result<Value> {
        let id = v["id"].as_str().unwrap_or("");
        let value = &v["value"];
        match op {
            "list_calendar_events" => {
                let start = string(v, "start")?;
                let end = string(v, "end")?;
                let mut rows = self.calendar_rows(start, end)?;
                if a.section("contacts").allows(Read) {
                    let first: i32 = start[..4].parse()?;
                    let last: i32 = end[..4].parse()?;
                    ensure!(last - first <= 100, "invalidEventRange");
                    for c in self.store.list_records("contacts")?.as_array().unwrap() {
                        let Some(date) = c["birthday"].as_str().filter(|s| s.len() == 10) else {
                            continue;
                        };
                        for yr in first..=last {
                            let year = format!("{yr:04}");
                            if year.as_str() < &date[..4] {
                                continue;
                            }
                            let day = chrono::NaiveDate::parse_from_str(
                                &format!("{year}{}", &date[4..]),
                                "%Y-%m-%d",
                            )
                            .or_else(|_| {
                                chrono::NaiveDate::parse_from_str(
                                    &format!("{year}-02-28"),
                                    "%Y-%m-%d",
                                )
                            })?;
                            let from = format!("{day}T00:00");
                            let to = format!("{}T00:00", day.succ_opt().unwrap());
                            if from.as_str() < end && to.as_str() > start {
                                rows.push(json!({"birthday":true,"contactId":c["id"],"title":c["name"],"allDay":true,"start":from,"end":to}));
                            }
                        }
                    }
                    rows.sort_by(|x, y| x["start"].as_str().cmp(&y["start"].as_str()));
                }
                Ok(page(v, rows))
            }
            "create_calendar_event" | "update_calendar_event" => {
                ensure!(
                    value.get("applyToSeries").is_none()
                        && value.get("scope").is_none()
                        && value.get("recurrence").is_none()
                        && value.get("reminders").is_none()
                        && value.get("occurrences").is_none()
                        && value.get("series").is_none_or(Value::is_null),
                    "invalidToolData"
                );
                let result = self.store.save_event(
                    (act == Edit).then(|| id.into()),
                    serde_json::from_value(value.clone())?,
                )?;
                Ok(json!({"id":result}))
            }
            "delete_calendar_event" => {
                self.store.delete_event(id)?;
                Ok(json!({}))
            }
            "read_profile" => {
                let p = self.store.active_profile()?;
                let (name,avatar)=self.store.db.query_row("SELECT login,avatar FROM profiles LEFT JOIN profile_avatars ON profile=id WHERE id=?",[p],|r|Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?)))?;
                let (tools, favorites) = self.store.tool_layout()?;
                Ok(
                    json!({"login":name,"avatar":avatar,"toolOrder":tools,"favoriteTools":favorites}),
                )
            }
            "update_profile" => {
                if let Some(avatar) = value["avatar"].as_str() {
                    self.store.set_avatar(Some(avatar.into()))?;
                } else {
                    self.store.set_tool_layout(
                        &serde_json::from_value::<Vec<String>>(value["toolOrder"].clone())?,
                        &serde_json::from_value::<Vec<String>>(value["favoriteTools"].clone())?,
                    )?;
                }
                Ok(json!({}))
            }
            "delete_avatar" => {
                self.store.set_avatar(None)?;
                Ok(json!({}))
            }
            "today_summary" => {
                let raw = self.store.today_summary(
                    string(v, "date")?,
                    v["startMs"].as_i64().unwrap(),
                    v["endMs"].as_i64().unwrap(),
                )?;
                let mut out = json!({});
                for (key, section) in [
                    ("expense", "finance"),
                    ("income", "finance"),
                    ("currency", "finance"),
                    ("diary", "diary"),
                    ("times", "timeTracking"),
                    ("library", "library"),
                    ("contacts", "contacts"),
                    ("decks", "cards"),
                    ("best", "typing"),
                    ("latest", "typing"),
                ] {
                    if a.section(section).allows(Read) {
                        out[key] = raw[key].clone();
                    }
                }
                Ok(out)
            }
            _ => self.record(a, act, v),
        }
    }
}
