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

pub(super) fn validate_avatar(avatar: &str) -> Result<()> {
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

// Match the registry's original order for profiles without a saved layout.
pub(super) const TOOLS: &[&str] = &[
    "today",
    "timeTracking",
    "library",
    "typing",
    "converter",
    "timer",
    "password",
    "qr",
    "json",
    "regex",
    "codec",
    "jwt",
    "http",
    "generator",
    "plot",
    "calendar",
    "diary",
    "finance",
    "contacts",
    "cards",
];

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

    pub(super) fn tool_layout(&self) -> Result<(Vec<String>, Vec<String>)> {
        let Some(profile) = &self.active else {
            return Ok((vec![], vec![]));
        };

        let mut order = self
            .db
            .prepare("SELECT tool FROM tool_order WHERE profile=? ORDER BY position")?
            .query_map([profile], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut favorites = self
            .db
            .prepare(
                "SELECT f.tool, o.favorite_position FROM favorite_tools f
             LEFT JOIN tool_order o USING(profile,tool) WHERE f.profile=?",
            )?
            .query_map([profile], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Option<usize>>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        order.retain(|id| TOOLS.contains(&id.as_str()));
        for &tool in TOOLS {
            if !order.iter().any(|id| id == tool) {
                order.push(tool.to_owned());
            }
        }

        favorites.retain(|(id, _)| TOOLS.contains(&id.as_str()));
        favorites.sort_by_key(|(id, position)| {
            position.unwrap_or_else(|| {
                TOOLS.len()
                    + TOOLS
                        .iter()
                        .position(|&tool| tool == id)
                        .unwrap_or_default()
            })
        });

        Ok((order, favorites.into_iter().map(|(id, _)| id).collect()))
    }

    pub(super) fn set_tool_layout(
        &mut self,
        order: &[String],
        favorites: &[String],
    ) -> Result<Value> {
        let tx = self.db.unchecked_transaction()?;
        self.write_layout(order, favorites)?;
        tx.commit()?;
        self.snapshot()
    }

    pub(super) fn write_layout(&self, order: &[String], favorites: &[String]) -> Result<()> {
        let profile = self.active_profile()?.to_owned();
        ensure!(
            order.len() == TOOLS.len()
                && TOOLS.iter().all(|&id| order.iter().any(|tool| tool == id)),
            "unknownTool"
        );
        ensure!(
            favorites.len() <= order.len()
                && favorites
                    .iter()
                    .enumerate()
                    .all(|(i, id)| order.contains(id) && !favorites[..i].contains(id)),
            "unknownTool"
        );

        let tx = &self.db;
        tx.execute("DELETE FROM tool_order WHERE profile=?", [&profile])?;
        tx.execute("DELETE FROM favorite_tools WHERE profile=?", [&profile])?;

        for (index, tool) in order.iter().enumerate() {
            let rank = favorites.iter().position(|id| id == tool);
            tx.execute(
                "INSERT INTO tool_order(profile,tool,position,favorite_position) VALUES(?,?,?,?)",
                params![profile, tool, index, rank],
            )?;

            if rank.is_some() {
                tx.execute(
                    "INSERT INTO favorite_tools(profile,tool) VALUES(?,?)",
                    params![profile, tool],
                )?;
            }
        }

        Ok(())
    }

    pub(super) fn set_tool_favorite(&mut self, tool: &str, favorite: bool) -> Result<Value> {
        let (order, mut favorites) = self.tool_layout()?;
        ensure!(TOOLS.contains(&tool), "unknownTool");

        if favorite {
            if !favorites.iter().any(|id| id == tool) {
                favorites.push(tool.to_owned());
            }
        } else {
            favorites.retain(|id| id != tool);
        }

        self.set_tool_layout(&order, &favorites)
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
        let update = id.is_some();
        let id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
        self.write_event(&id, event, update)?;
        Ok(json!(id))
    }

    pub(super) fn write_event(&self, id: &str, event: EventInput, update: bool) -> Result<()> {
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

        let sql = if update {
            "UPDATE calendar_events SET title=?,description=?,start=?,end=?,all_day=?,color=?
             WHERE profile=? AND id=?"
        } else {
            "INSERT INTO calendar_events(title,description,start,end,all_day,color,profile,id)
             VALUES(?,?,?,?,?,?,?,?)"
        };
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

        Ok(())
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
