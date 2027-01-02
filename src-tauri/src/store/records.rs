use super::Store;
use anyhow::{ensure, Result};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

// SQL identifiers are taken exclusively from this list, never from user data.
pub(super) const TABLES: &[(&str, Option<&str>)] = &[
    ("timer_preferences", None),
    ("today_preferences", None),
    ("time_projects", None),
    ("time_entries", Some("time_projects")),
    ("library_items", None),
    ("typing_results", None),
    ("typing_texts", None),
    ("typing_preferences", None),
    ("diary_entries", None),
    ("contacts", None),
    ("finance_settings", None),
    ("finance_categories", None),
    ("finance_accounts", None),
    ("finance_budgets", None),
    ("finance_schedules", None),
    ("finance_transactions", None),
    ("language_decks", None),
    ("language_cards", Some("language_decks")),
    ("http_collections", None),
    ("http_requests", Some("http_collections")),
    ("http_environments", None),
    ("http_variables", Some("http_environments")),
    ("world_clocks", None),
    ("recorder_preferences", None),
    ("recordings", None),
    ("tournaments", None),
    ("widget_preferences", None),
    ("diary_photos", Some("diary_entries")),
    ("diary_preferences", None),
    ("tracking_preferences", None),
    ("calendar_rules", None),
];

pub(super) fn init(db: &Connection) -> Result<()> {
    for (table, parent) in TABLES {
        let link = match parent {
            Some(p) => format!(
                ", FOREIGN KEY(profile,parent) REFERENCES {p}(profile,id)
                 ON DELETE CASCADE, CHECK(parent IS NOT NULL)"
            ),
            None => String::new(),
        };

        db.execute_batch(&format!(
            "CREATE TABLE IF NOT EXISTS {table}(
                 profile TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
                 id TEXT NOT NULL, parent TEXT, data TEXT NOT NULL,
                 PRIMARY KEY(profile,id) {link}
             );"
        ))?;
    }

    db.execute_batch("CREATE TRIGGER IF NOT EXISTS diary_photo_cleanup AFTER UPDATE OF data ON diary_entries BEGIN
      DELETE FROM diary_photos WHERE profile=NEW.profile AND parent=NEW.id AND id NOT IN (SELECT json_extract(value,'$.id') FROM json_each(NEW.data,'$.photos'));
    END;")?;
    Ok(())
}

pub(super) fn table(kind: &str) -> Result<&'static str> {
    TABLES
        .iter()
        .find(|(t, _)| *t == kind)
        .map(|p| p.0)
        .ok_or_else(|| anyhow::anyhow!("unknownTool"))
}

pub(super) fn validate(kind: &str, row: &Value) -> Result<()> {
    let text = |key: &str| row[key].as_str().unwrap_or("").trim();
    let date = |key: &str| {
        let raw = row[key].as_str().unwrap_or("");
        raw.len() == 10
            && !raw.starts_with("0000")
            && chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
                .is_ok_and(|d| d.to_string() == raw)
    };

    let valid = match kind {
        "calendar_rules" => return super::recurrence::validate(row),
        "widget_preferences" => {
            matches!(
                text("id"),
                "watch"
                    | "countdown"
                    | "tracking"
                    | "recorder"
                    | "worldClock"
                    | "calendar"
                    | "quick"
            ) && ["inside", "desktop", "compact", "always", "locked", "top"]
                .iter()
                .all(|k| row[k].is_boolean())
                && row["width"]
                    .as_u64()
                    .is_some_and(|n| (240..=600).contains(&n))
                && row["opacity"]
                    .as_u64()
                    .is_some_and(|n| (25..=100).contains(&n))
                && ["fg", "bg"].iter().all(|k| {
                    row[k].as_str().is_some_and(|s| {
                        s.is_empty()
                            || (s.len() == 7
                                && s.starts_with('#')
                                && s[1..].bytes().all(|b| b.is_ascii_hexdigit()))
                    })
                })
                && row["zones"]
                    .as_array()
                    .is_some_and(|a| a.len() <= 100 && a.iter().all(Value::is_string))
        }
        "tournaments" => {
            let mut ids = std::collections::HashSet::new();
            // Vue number fields can be temporarily empty in an autosaved draft.
            let numeric = |v: &Value| v.is_number() || v == "";
            row["name"].is_string()
                && matches!(text("format"), "cup" | "league" | "groups")
                && ["groups", "qualify", "extra", "win", "draw", "loss"]
                    .iter()
                    .all(|k| numeric(&row[k]))
                && row["teams"].as_array().is_some_and(|a| {
                    a.len() <= 256
                        && a.iter().all(|p| {
                            p["id"].as_str().is_some_and(|id| {
                                !id.is_empty() && !id.contains('_') && ids.insert(id)
                            }) && p["name"].is_string()
                                && p["members"].is_string()
                                && numeric(&p["rating"])
                        })
                })
                && row["scores"].as_object().is_some_and(|scores| {
                    scores.values().all(|s| {
                        s["a"].is_u64()
                            && s["b"].is_u64()
                            && s.get("winner").is_none_or(|winner| {
                                winner.as_str().is_some_and(|id| ids.contains(id))
                            })
                    })
                })
                && row["ties"].as_array().is_some_and(|a| {
                    a.len() == 4
                        && ["seed", "direct", "scored", "difference"]
                            .iter()
                            .all(|k| a.iter().any(|v| v == k))
                })
        }
        "world_clocks" => {
            let mut zones = std::collections::HashSet::new();
            text("id") == "prefs"
                && row["cities"].as_array().is_some_and(|cities| {
                    cities.len() <= 100
                        && cities.iter().all(|city| {
                            city["zone"]
                                .as_str()
                                .is_some_and(|z| !z.is_empty() && z.len() <= 100 && zones.insert(z))
                                && city["today"].is_boolean()
                                && ["from", "to"]
                                    .iter()
                                    .all(|k| city[k].as_u64().is_some_and(|n| n < 1440))
                        })
                        && (cities.is_empty() || zones.contains(text("base")))
                })
        }
        "recorder_preferences" => {
            text("id") == "prefs" && row["compact"].is_boolean() && row["desktop"].is_boolean()
        }
        "recordings" => {
            use base64::prelude::*;
            !text("name").is_empty()
                && row["at"].as_u64().is_some()
                && row["duration"].as_u64().is_some()
                && matches!(
                    text("mime"),
                    "audio/webm" | "audio/ogg" | "audio/mp4" | "audio/wav"
                )
                && !text("data").is_empty()
                && BASE64_STANDARD.decode(text("data")).is_ok()
        }
        "today_preferences" => {
            text("id") == "prefs"
                && row["auto"].is_boolean()
                && row.get("allBoards").is_none_or(Value::is_boolean)
                && row.get("blocks").is_none_or(|v| {
                    v.as_array().is_some_and(|a| {
                        let mut ids = std::collections::HashSet::new();
                        a.iter().all(|b| {
                            b["id"].as_str().is_some_and(|id| {
                                ids.insert(id)
                                    && (id.starts_with("board:")
                                        || matches!(id, "worldClock" | "week")
                                        || row["order"]
                                            .as_array()
                                            .is_some_and(|order| order.iter().any(|k| k == id)))
                            }) && b["visible"].is_boolean()
                                && b["x"].as_u64().is_some_and(|x| x < 12)
                                && b["y"].as_u64().is_some_and(|y| y < 100000)
                                && b["width"].as_u64().is_some_and(|w| (1..=12).contains(&w))
                                && b["height"].as_u64().is_some_and(|h| (1..=24).contains(&h))
                        })
                    })
                })
                && row["order"].as_array().is_some_and(|a| a.len() == 9)
                && ["order", "enabled"].iter().all(|k| {
                    row[k].as_array().is_some_and(|a| {
                        let mut seen = std::collections::HashSet::new();
                        a.iter().all(|v| {
                            matches!(
                                v.as_str(),
                                Some(
                                    "calendar"
                                        | "timeTracking"
                                        | "timer"
                                        | "recent"
                                        | "diary"
                                        | "finance"
                                        | "library"
                                        | "cards"
                                        | "typing"
                                )
                            ) && seen.insert(v)
                        })
                    })
                })
        }
        "tracking_preferences" => {
            text("id") == "prefs" && row["desktop"].is_boolean() && row["inside"].is_boolean()
        }
        "time_projects" => {
            !text("name").is_empty()
                && row["archived"].is_boolean()
                && crate::documents::color(text("color"))
        }
        "time_entries" => {
            row["start"].as_i64().is_some_and(|s| {
                s >= 0 && (row["end"].is_null() || row["end"].as_i64().is_some_and(|e| e > s))
            }) && row["notes"].is_string()
                && row.get("task").is_none_or(|v| {
                    v["uid"]
                        .as_str()
                        .is_some_and(|id| !id.is_empty() && id.len() <= 100)
                        && v["number"].as_u64().is_some_and(|n| n > 0)
                })
                && row
                    .get("paused")
                    .is_none_or(|v| v.is_boolean() && (v != true || !row["end"].is_null()))
        }
        "library_items" => {
            !text("name").is_empty()
                && matches!(text("kind"), "book" | "film" | "series" | "game")
                && matches!(
                    text("status"),
                    "planned" | "current" | "paused" | "finished" | "dropped"
                )
                && row["rating"].as_u64().is_some_and(|n| n <= 10)
                && ["progress", "total", "season"]
                    .iter()
                    .all(|k| row[k].as_u64().is_some())
                && (text("cover").is_empty()
                    || text("cover").starts_with("data:image/jpeg;base64,"))
        }
        "typing_texts" => {
            !text("name").is_empty()
                && !text("body").is_empty()
                && matches!(text("lang"), "ru" | "en")
        }
        "typing_preferences" => {
            text("id") == "prefs"
                && matches!(text("lang"), "ru" | "en")
                && matches!(text("mode"), "duration" | "words" | "custom")
                && row["keys"].is_boolean()
                && ["textRu", "textEn"].iter().all(|key| {
                    row.get(key)
                        .is_none_or(|v| v.as_str().is_some_and(|id| id.len() <= 100))
                })
                && matches!(row["count"].as_u64(), Some(10 | 25 | 50 | 100))
                && matches!(row["length"].as_u64(), Some(15 | 30 | 60 | 120))
        }
        "typing_results" => {
            row.get("exercise")
                .is_none_or(|v| matches!(v.as_str(), Some("Text" | "Code" | "Weak")))
                && row.get("metrics").is_none_or(|v| {
                    v.as_object().is_some_and(|metrics| {
                        metrics.iter().all(|(k, m)| {
                            k.encode_utf16().count() <= 2
                                && ["attempts", "errors", "ms", "timed"]
                                    .iter()
                                    .all(|key| m[*key].is_u64())
                        })
                    })
                })
                && row["at"].as_i64().is_some()
                && ["speed", "accuracy", "seconds"]
                    .iter()
                    .all(|k| row[k].as_u64().is_some())
                && row["errors"].is_object()
                && row["accuracy"].as_u64().is_some_and(|n| n <= 100)
                && matches!(text("lang"), "ru" | "en")
        }
        "timer_preferences" => {
            text("id") == "prefs"
                && row["volume"]
                    .as_f64()
                    .is_some_and(|v| (0.0..=1.0).contains(&v))
                && ["sound", "showTimer", "showWatch"]
                    .iter()
                    .all(|k| row[*k].is_boolean())
                && ["desktopTimer", "desktopWatch"]
                    .iter()
                    .all(|key| row.get(key).is_none_or(Value::is_boolean))
        }
        "diary_photos" => {
            use base64::prelude::*;
            date("parent")
                && ["data", "thumb"].iter().all(|k| {
                    text(k).split_once(",").is_some_and(|(header, raw)| {
                        matches!(
                            header,
                            "data:image/jpeg;base64"
                                | "data:image/png;base64"
                                | "data:image/webp;base64"
                        ) && BASE64_STANDARD
                            .decode(raw)
                            .is_ok_and(|bytes| !bytes.is_empty())
                    })
                })
        }
        "diary_preferences" => text("id") == "prefs" && row["memories"].is_boolean(),
        "diary_entries" => {
            date("id")
                && row["body"].is_string()
                && row.get("comment").is_none_or(Value::is_string)
                && row.get("tags").is_none_or(|tags| {
                    tags.as_array()
                        .is_some_and(|a| a.iter().all(Value::is_string))
                })
                && row.get("photos").is_none_or(|v| {
                    v.as_array().is_some_and(|a| {
                        a.iter()
                            .all(|p| p["id"].is_string() && p["caption"].is_string())
                    })
                })
                && row["mood"].as_u64().is_some_and(|n| n <= 5)
        }
        "contacts" => !text("name").is_empty() && (text("birthday").is_empty() || date("birthday")),
        "finance_settings" => {
            text("id") == "settings"
                && row["opening"]
                    .as_i64()
                    .is_some_and(|n| n.unsigned_abs() <= 9_007_199_254_740_991)
                && matches!(
                    text("currency"),
                    "RUB" | "USD" | "EUR" | "GBP" | "KZT" | "CNY" | "BYN" | "UAH"
                )
        }
        "finance_accounts" => {
            text("id") != "main"
                && !text("name").is_empty()
                && matches!(text("type"), "card" | "cash" | "savings")
                && crate::documents::color(text("color"))
                && row["archived"].is_boolean()
                && row["opening"]
                    .as_i64()
                    .is_some_and(|n| n.unsigned_abs() <= 9_007_199_254_740_991)
        }
        "finance_budgets" => {
            !text("category").is_empty()
                && text("month").len() == 7
                && chrono::NaiveDate::parse_from_str(&format!("{}-01", text("month")), "%Y-%m-%d")
                    .is_ok()
                && row["limit"]
                    .as_u64()
                    .is_some_and(|n| (1..=9_007_199_254_740_991).contains(&n))
        }
        "finance_schedules" | "finance_transactions" => {
            date("date")
                && row["cents"]
                    .as_i64()
                    .is_some_and(|n| n != 0 && n.unsigned_abs() <= 9_007_199_254_740_991)
                && !text("category").is_empty()
                && (kind != "finance_schedules"
                    || matches!(text("interval"), "day" | "week" | "month" | "year"))
                && (row.get("to").is_none()
                    || (kind == "finance_transactions"
                        && row["cents"].as_i64().unwrap() < 0
                        && !text("to").is_empty()
                        && text("to") != row["account"].as_str().unwrap_or("main")))
        }
        "language_cards" => !text("front").is_empty() && !text("back").is_empty(),
        "language_decks" => {
            !text("name").is_empty() && !text("from").is_empty() && !text("to").is_empty()
        }
        "http_requests" => {
            ensure!(crate::http_template::valid_template(row), "unsafeTemplate");
            true
        }
        "http_variables" => {
            row.as_object().is_some_and(|o| {
                o.keys()
                    .all(|k| matches!(k.as_str(), "id" | "parent" | "name" | "secret" | "value"))
            }) && !text("name").is_empty()
                && row["value"].is_string()
                && row["secret"]
                    .as_bool()
                    .is_some_and(|s| !s || row["value"] == "")
        }
        _ => !text("name").is_empty(),
    };
    ensure!(valid, "invalidToolData");

    Ok(())
}

impl Store {
    pub(super) fn today_summary(&self, date: &str, start: i64, end: i64) -> Result<Value> {
        let p = self.active_profile()?;
        ensure!(
            chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok() && start < end,
            "invalidToolData"
        );
        let rows = |sql: &str| -> Result<Value> {
            let mut stmt = self.db.prepare(sql)?;
            let mut out = Vec::<Value>::new();
            for raw in stmt.query_map([p], |r| r.get::<_, String>(0))? {
                out.push(serde_json::from_str(&raw?)?);
            }
            Ok(Value::Array(out))
        };

        let (expense, income, currency): (i64, i64, String) = self.db.query_row(
            "SELECT coalesce(sum(max(-json_extract(data,'$.cents'),0)),0),
                    coalesce(sum(max(json_extract(data,'$.cents'),0)),0),
                    coalesce((SELECT json_extract(data,'$.currency') FROM finance_settings WHERE profile=?1),'RUB')
             FROM finance_transactions
             WHERE profile=?1 AND json_extract(data,'$.to') IS NULL AND substr(json_extract(data,'$.date'),1,7)=substr(?2,1,7)",
            params![p, date],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;

        let diary: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM diary_entries WHERE profile=? AND id=?)",
            params![p, date],
            |r| r.get(0),
        )?;

        let (latest, best): (i64, i64) = self.db.query_row(
            "SELECT coalesce((SELECT json_extract(data,'$.speed') FROM typing_results WHERE profile=?1 ORDER BY rowid DESC LIMIT 1),0),
                    coalesce(max(json_extract(data,'$.speed')),0)
             FROM typing_results WHERE profile=?1",
            [p],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        let mut stmt = self.db.prepare(
            "SELECT parent,sum(max(0,min(coalesce(json_extract(data,'$.end'),?3),?3)-max(json_extract(data,'$.start'),?2)))
             FROM time_entries WHERE profile=?1 AND json_extract(data,'$.start')<?3
             AND coalesce(json_extract(data,'$.end'),?3)>?2 GROUP BY parent",
        )?;

        let times = stmt
            .query_map(params![p, start, end], |r| {
                Ok(json!({"id":r.get::<_,String>(0)?,"ms":r.get::<_,i64>(1)?}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let library = rows(
            "SELECT json_quote(json_extract(data,'$.name')) FROM library_items
             WHERE profile=? AND json_extract(data,'$.status')='current'
             ORDER BY rowid DESC LIMIT 3",
        )?;
        let decks =
            rows("SELECT data FROM language_decks WHERE profile=? ORDER BY rowid DESC LIMIT 4")?;
        let contacts = rows(
            "SELECT json_object('id',id,'name',json_extract(data,'$.name'),
                     'surname',coalesce(json_extract(data,'$.surname'),''),
                     'birthday',json_extract(data,'$.birthday'))
             FROM contacts WHERE profile=? AND json_extract(data,'$.birthday')!=''",
        )?;

        Ok(json!({
            "expense":expense, "income":income, "currency":currency, "diary":diary,
            "latest":latest, "best":best, "times":times, "library":library,
            "decks":decks, "contacts":contacts
        }))
    }

    // The catalog must not move all audio through the WebView on every refresh.
    pub(super) fn recordings(&self, id: Option<String>) -> Result<Value> {
        let profile = self.active_profile()?;
        if let Some(key) = id {
            let data: String = self.db.query_row(
                "SELECT data FROM recordings WHERE profile=? AND id=?",
                params![profile, key],
                |r| r.get(0),
            )?;
            return Ok(serde_json::from_str(&data)?);
        }
        let mut stmt = self.db.prepare(
            "SELECT json_remove(data,'$.data') FROM recordings WHERE profile=? ORDER BY rowid DESC",
        )?;
        let rows = stmt.query_map([profile], |r| r.get::<_, String>(0))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(serde_json::from_str(&row?)?);
        }
        Ok(Value::Array(items))
    }

    pub(super) fn list_records(&self, kind: &str) -> Result<Value> {
        if kind == "active_time" {
            let mut stmt = self.db.prepare(
                "SELECT data FROM time_entries
                 WHERE profile=? AND (json_extract(data,'$.end') IS NULL OR json_extract(data,'$.paused')=1) LIMIT 1",
            )?;
            let mut rows = stmt.query([self.active_profile()?])?;
            return Ok(match rows.next()? {
                Some(r) => Value::Array(vec![serde_json::from_str(&r.get::<_, String>(0)?)?]),
                None => json!([]),
            });
        }
        let table = table(kind)?;
        let mut stmt = self.db.prepare(&format!(
            "SELECT data FROM {table} WHERE profile=? ORDER BY rowid DESC"
        ))?;
        let rows = stmt.query_map([self.active_profile()?], |r| r.get::<_, String>(0))?;
        let mut data = Vec::new();

        for row in rows {
            data.push(serde_json::from_str(&row?)?);
        }

        Ok(Value::Array(data))
    }

    pub(super) fn save_record(&self, kind: &str, row: Value) -> Result<Value> {
        self.write_record(kind, row, false)
    }

    pub(super) fn write_record(&self, kind: &str, row: Value, create: bool) -> Result<Value> {
        let table = table(kind)?;
        let id = row["id"].as_str().unwrap_or("");
        let parent = row["parent"].as_str();
        ensure!(!id.is_empty() && id.len() <= 100, "invalidToolData");
        validate(table, &row)?;

        if table == "time_entries" && (row["end"].is_null() || row["paused"] == true) {
            let running: bool = self.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM time_entries
                 WHERE profile=? AND id!=? AND (json_extract(data,'$.end') IS NULL OR json_extract(data,'$.paused')=1))",
                params![self.active_profile()?, id],
                |r| r.get(0),
            )?;

            ensure!(!running, "invalidToolData");
        }

        if matches!(table, "finance_schedules" | "finance_transactions") {
            for field in ["account", "to"] {
                if let Some(value) = row.get(field) {
                    let account = value
                        .as_str()
                        .ok_or_else(|| anyhow::anyhow!("invalidToolData"))?;
                    ensure!(account=="main"||self.db.query_row("SELECT EXISTS(SELECT 1 FROM finance_accounts WHERE profile=? AND id=?)",params![self.active_profile()?,account],|r|r.get::<_,bool>(0))?,"invalidToolData");
                }
            }
        }
        if table == "finance_settings" {
            let profile = self.active_profile()?;
            let locked: bool = self.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM finance_transactions WHERE profile=?)",
                [profile],
                |r| r.get(0),
            )?;

            if locked {
                let currency:String=self.db.query_row(
                    "SELECT COALESCE(
                       (SELECT json_extract(data,'$.currency') FROM finance_settings WHERE profile=?),
                       'RUB'
                     )",
                    [profile],|r|r.get(0)
                )?;

                ensure!(row["currency"] == currency, "invalidToolData");
            }
        }

        let data = serde_json::to_string(&row)?;
        ensure!(data.len() <= 16 * 1024 * 1024, "invalidToolData");
        let conflict = if create {
            ""
        } else {
            "ON CONFLICT(profile,id) DO UPDATE SET data=excluded.data,parent=excluded.parent"
        };
        self.db.execute(
            &format!("INSERT INTO {table}(profile,id,parent,data) VALUES(?,?,?,?) {conflict}"),
            params![self.active_profile()?, id, parent, data],
        )?;
        Ok(Value::Null)
    }

    pub(super) fn delete_record(&self, kind: &str, id: &str) -> Result<Value> {
        let table = table(kind)?;

        if table == "finance_accounts" {
            anyhow::bail!("invalidToolData");
        }
        if matches!(table, "finance_categories" | "finance_settings") {
            for source in ["finance_budgets", "finance_schedules"] {
                ensure!(!self.db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {source} WHERE profile=? AND (? OR json_extract(data,'$.category')=?))"),params![self.active_profile()?,table=="finance_settings",id],|r|r.get::<_,bool>(0))?,"invalidToolData");
            }
            let used: bool = self.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM finance_transactions
                 WHERE profile=? AND (? OR json_extract(data,'$.category')=?))",
                params![self.active_profile()?, table == "finance_settings", id],
                |r| r.get(0),
            )?;

            ensure!(!used, "invalidToolData");
        }

        let count = self.db.execute(
            &format!("DELETE FROM {table} WHERE profile=? AND id=?"),
            [self.active_profile()?, id],
        )?;
        ensure!(count == 1, "missingFile");
        Ok(Value::Null)
    }
}
