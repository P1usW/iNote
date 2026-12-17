use super::Store;
use anyhow::{ensure, Result};
use rusqlite::{params, Connection};
use serde_json::Value;

// SQL identifiers are taken exclusively from this list, never from user data.
const TABLES: &[(&str, Option<&str>)] = &[
    ("timer_preferences", None),
    ("diary_entries", None),
    ("contacts", None),
    ("finance_settings", None),
    ("finance_categories", None),
    ("finance_transactions", None),
    ("language_decks", None),
    ("language_cards", Some("language_decks")),
    ("http_collections", None),
    ("http_requests", Some("http_collections")),
    ("http_environments", None),
    ("http_variables", Some("http_environments")),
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

    Ok(())
}

fn table(kind: &str) -> Result<&'static str> {
    TABLES
        .iter()
        .find(|(t, _)| *t == kind)
        .map(|p| p.0)
        .ok_or_else(|| anyhow::anyhow!("unknownTool"))
}

fn validate(kind: &str, row: &Value) -> Result<()> {
    let text = |key: &str| row[key].as_str().unwrap_or("").trim();
    let date = |key: &str| {
        let raw = row[key].as_str().unwrap_or("");
        raw.len() == 10
            && !raw.starts_with("0000")
            && chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
                .is_ok_and(|d| d.to_string() == raw)
    };

    let valid = match kind {
        "timer_preferences" => {
            text("id") == "prefs"
                && row["volume"]
                    .as_f64()
                    .is_some_and(|v| (0.0..=1.0).contains(&v))
                && ["sound", "showTimer", "showWatch"]
                    .iter()
                    .all(|k| row[*k].is_boolean())
        }
        "diary_entries" => {
            date("id") && row["body"].is_string() && row["mood"].as_u64().is_some_and(|n| n <= 5)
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
        "finance_transactions" => {
            date("date")
                && row["cents"]
                    .as_i64()
                    .is_some_and(|n| n != 0 && n.unsigned_abs() <= 9_007_199_254_740_991)
                && !text("category").is_empty()
        }
        "language_cards" => !text("front").is_empty() && !text("back").is_empty(),
        "language_decks" => {
            !text("name").is_empty() && !text("from").is_empty() && !text("to").is_empty()
        }
        "http_requests" => {
            ensure!(crate::http::valid_template(row), "unsafeTemplate");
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
    pub(super) fn list_records(&self, kind: &str) -> Result<Value> {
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
        let table = table(kind)?;
        let id = row["id"].as_str().unwrap_or("");
        let parent = row["parent"].as_str();
        ensure!(!id.is_empty() && id.len() <= 100, "invalidToolData");
        validate(table, &row)?;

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
        self.db.execute(
            &format!(
                "INSERT INTO {table}(profile,id,parent,data) VALUES(?,?,?,?)
                 ON CONFLICT(profile,id) DO UPDATE SET data=excluded.data,parent=excluded.parent"
            ),
            params![self.active_profile()?, id, parent, data],
        )?;
        Ok(Value::Null)
    }

    pub(super) fn delete_record(&self, kind: &str, id: &str) -> Result<Value> {
        let table = table(kind)?;

        if matches!(table, "finance_categories" | "finance_settings") {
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
