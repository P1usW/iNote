use super::Store;
use anyhow::{ensure, Result};
use base64::prelude::*;
use chrono::NaiveDateTime;
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Cursor;
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    title: String,
    description: String,
    start: String,
    end: String,
    all_day: bool,
    color: String,
}

// Local wall times use one fixed-width representation so SQLite can compare them as text.
fn check_range(start: &str, end: &str, all_day: bool) -> Result<()> {
    for value in [start, end] {
        let format = "%Y-%m-%dT%H:%M";
        ensure!(
            value.len() == 16
                && !value.starts_with("0000")
                && NaiveDateTime::parse_from_str(value, format)
                    .is_ok_and(|date| date.format(format).to_string() == value)
                && (!all_day || value.ends_with("T00:00")),
            "invalidEventRange"
        );
    }

    ensure!(start < end, "invalidEventRange");
    Ok(())
}

fn validate_avatar(avatar: &str) -> Result<()> {
    ensure!(avatar.len() <= 512 * 1024, "invalidAvatar");
    let bytes = BASE64_STANDARD.decode(avatar)?;
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info()?;
    let info = reader.info();
    ensure!(
        info.width == 256 && info.height == 256 && info.animation_control.is_none(),
        "invalidAvatar"
    );

    let size = reader
        .output_buffer_size()
        .ok_or_else(|| anyhow::anyhow!("invalidAvatar"))?;
    reader.next_frame(&mut vec![0; size])?;
    Ok(())
}

impl Store {
    pub(super) fn set_avatar(&self, avatar: Option<String>) -> Result<Value> {
        let profile = self.active_profile()?;

        if let Some(data) = avatar {
            validate_avatar(&data).map_err(|_| anyhow::anyhow!("invalidAvatar"))?;
            self.db.execute(
                "INSERT INTO profile_avatars(profile,avatar) VALUES(?,?)
                 ON CONFLICT(profile) DO UPDATE SET avatar=excluded.avatar",
                params![profile, data],
            )?;
        } else {
            self.db
                .execute("DELETE FROM profile_avatars WHERE profile=?", [profile])?;
        }

        self.snapshot()
    }

    pub(super) fn set_tool_favorite(&self, tool: &str, favorite: bool) -> Result<Value> {
        let profile = self.active_profile()?;
        ensure!(
            matches!(
                tool,
                "converter"
                    | "timer"
                    | "password"
                    | "qr"
                    | "json"
                    | "regex"
                    | "codec"
                    | "jwt"
                    | "http"
                    | "generator"
                    | "plot"
                    | "calendar"
                    | "diary"
                    | "finance"
                    | "contacts"
                    | "cards"
                    | "today"
                    | "timeTracking"
                    | "library"
                    | "typing"
            ),
            "unknownTool"
        );

        let sql = if favorite {
            "INSERT OR IGNORE INTO favorite_tools(profile,tool) VALUES(?,?)"
        } else {
            "DELETE FROM favorite_tools WHERE profile=? AND tool=?"
        };
        self.db.execute(sql, [profile, tool])?;

        self.snapshot()
    }

    pub(super) fn list_events(&self, start: &str, end: &str) -> Result<Value> {
        let profile = self.active_profile()?;
        check_range(start, end, false)?;

        let mut stmt = self.db.prepare(
            "SELECT id,title,description,start,end,all_day,color FROM calendar_events
             WHERE profile=? AND start < ? AND end > ?
             ORDER BY all_day DESC, start, end, id",
        )?;
        let rows = stmt.query_map([profile, end, start], |row| {
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "title": row.get::<_, String>(1)?,
                "description": row.get::<_, String>(2)?,
                "start": row.get::<_, String>(3)?,
                "end": row.get::<_, String>(4)?,
                "allDay": row.get::<_, bool>(5)?,
                "color": row.get::<_, String>(6)?,
            }))
        })?;

        Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
    }

    pub(super) fn save_event(&self, id: Option<String>, event: EventInput) -> Result<Value> {
        let profile = self.active_profile()?;
        let title = event.title.trim();
        ensure!(
            !title.is_empty() && !title.chars().any(char::is_control),
            "invalidEventTitle"
        );
        ensure!(
            event.color.len() == 7
                && event.color.starts_with('#')
                && event.color[1..].bytes().all(|b| b.is_ascii_hexdigit()),
            "invalidEventColor"
        );
        check_range(&event.start, &event.end, event.all_day)?;

        let sql = if id.is_some() {
            "UPDATE calendar_events SET title=?,description=?,start=?,end=?,all_day=?,color=?
             WHERE profile=? AND id=?"
        } else {
            "INSERT INTO calendar_events(title,description,start,end,all_day,color,profile,id)
             VALUES(?,?,?,?,?,?,?,?)"
        };
        let id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let count = self.db.execute(
            sql,
            params![
                title,
                event.description,
                event.start,
                event.end,
                event.all_day,
                event.color,
                profile,
                id
            ],
        )?;
        ensure!(count == 1, "missingEvent");

        Ok(json!(id))
    }

    pub(super) fn delete_event(&self, id: &str) -> Result<Value> {
        let profile = self.active_profile()?;
        let count = self.db.execute(
            "DELETE FROM calendar_events WHERE profile=? AND id=?",
            [profile, id],
        )?;
        ensure!(count == 1, "missingEvent");

        Ok(Value::Null)
    }
}
