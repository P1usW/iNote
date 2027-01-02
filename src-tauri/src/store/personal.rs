use super::Store;
use anyhow::{ensure, Result};
use base64::prelude::*;
use chrono::{Days, NaiveDateTime, NaiveTime};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Cursor;
use uuid::Uuid;

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Reminder {
    pub(super) id: String,
    pub(super) minutes: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) until: Option<u64>,
    #[serde(default)]
    pub(super) done: bool,
}

pub(super) fn preserve_status(rules: &mut [Reminder], previous: &str) -> Result<()> {
    let old: Vec<Reminder> = serde_json::from_str(previous)?;
    for r in rules {
        if let Some(saved) = old
            .iter()
            .find(|p| p.id == r.id && p.minutes == r.minutes && p.at == r.at && p.time == r.time)
        {
            r.done = saved.done;
            r.until = saved.until;
        } else {
            r.done = false;
            r.until = None;
        }
    }
    Ok(())
}

pub(super) fn validate_rules(rules: &[Reminder]) -> Result<()> {
    let mut ids = std::collections::HashSet::new();
    ensure!(rules.len() <= 32, "invalidToolData");
    for r in rules {
        ensure!(
            Uuid::parse_str(&r.id).is_ok() && ids.insert(&r.id) && r.minutes <= 525600,
            "invalidToolData"
        );
        if let Some(at) = &r.at {
            check_range(at, "9999-12-31T23:59", false)?;
        }
        if let Some(time) = &r.time {
            ensure!(
                time.len() == 5 && NaiveTime::parse_from_str(time, "%H:%M").is_ok(),
                "invalidEventRange"
            );
        }
    }
    Ok(())
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    pub(super) title: String,
    pub(super) description: String,
    pub(super) start: String,
    pub(super) end: String,
    pub(super) all_day: bool,
    pub(super) color: String,
    pub(super) reminders: Option<Vec<Reminder>>,
    pub(super) series: Option<String>,
    pub(super) recurrence: Option<super::recurrence::Rule>,
    pub(super) scope: Option<String>,
    repeat_days: Option<u32>,
    occurrences: Option<u32>,
    #[serde(default)]
    apply_to_series: bool,
}

const EVENT_FIELDS: &str = "SELECT id,title,description,start,end,all_day,color,reminders,series FROM calendar_events WHERE profile=?1";

fn shifted(value: &str, days: i64) -> Result<String> {
    let date = NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M")?;
    let shifted = if days < 0 {
        date.checked_sub_days(Days::new(days.unsigned_abs()))
    } else {
        date.checked_add_days(Days::new(days as u64))
    };
    Ok(shifted
        .ok_or_else(|| anyhow::anyhow!("invalidEventRange"))?
        .format("%Y-%m-%dT%H:%M")
        .to_string())
}

pub(super) fn shift_rules(rules: &mut [Reminder], days: i64) -> Result<()> {
    for r in rules.iter_mut() {
        if let Some(at) = &r.at {
            r.at = Some(shifted(at, days)?);
        }
        r.until = None;
        r.done = false;
    }
    validate_rules(rules)
}

// Local wall times use one fixed-width representation so SQLite can compare them as text.
pub(super) fn check_range(start: &str, end: &str, all_day: bool) -> Result<()> {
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
    "diff",
    "formats",
    "recorder",
    "worldClock",
    "randomChoice",
    "screenStudio",
    "widgetCenter",
    "audioStudio",
    "tournaments",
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
        let tx = self
            .db
            .is_autocommit()
            .then(|| self.db.unchecked_transaction())
            .transpose()?;
        self.write_layout(order, favorites)?;
        if let Some(tx) = tx {
            tx.commit()?;
        }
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
        check_range(start, end, false)?;
        let mut rows = self.event_rows(
            "AND start < ?2 AND end > ?3 ORDER BY all_day DESC, start, end, id",
            &[end, start],
        )?;
        let items = rows.as_array_mut().unwrap();
        items.extend(self.series_events(start, end, false)?);
        items.sort_by(|a, b| a["start"].as_str().cmp(&b["start"].as_str()));
        Ok(rows)
    }

    pub(super) fn reminder_events(&self) -> Result<Value> {
        let mut rows = self.event_rows("AND reminders != '[]'", &[])?;
        let end: String = self.db.query_row(
            "SELECT strftime('%Y-%m-%dT00:00','now','localtime','+368 days')",
            [],
            |r| r.get(0),
        )?;
        rows.as_array_mut()
            .unwrap()
            .extend(self.series_events("0001-01-01T00:00", &end, true)?);
        Ok(rows)
    }

    pub(super) fn event_rows(&self, filter: &str, args: &[&str]) -> Result<Value> {
        let mut stmt = self.db.prepare(&format!("{EVENT_FIELDS} {filter}"))?;
        let values = std::iter::once(self.active_profile()?).chain(args.iter().copied());
        let rows = stmt.query_map(rusqlite::params_from_iter(values), |row| {
            let rules: String = row.get(7)?;
            let rules: Value = serde_json::from_str(&rules).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    7,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })?;
            Ok(json!({
                "id": row.get::<_, String>(0)?,
                "title": row.get::<_, String>(1)?,
                "description": row.get::<_, String>(2)?,
                "start": row.get::<_, String>(3)?,
                "end": row.get::<_, String>(4)?,
                "allDay": row.get::<_, bool>(5)?,
                "color": row.get::<_, String>(6)?,
                "reminders": rules,
                "series":row.get::<_,Option<String>>(8)?,
            }))
        })?;

        Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
    }

    pub(super) fn resolve_reminder(
        &self,
        id: &str,
        rule: &str,
        until: Option<u64>,
    ) -> Result<Value> {
        let profile = self.active_profile()?;
        if id.contains('@') {
            return self.resolve_series(id, rule, until);
        }
        let data: String = self.db.query_row(
            "SELECT reminders FROM calendar_events WHERE profile=? AND id=?",
            params![profile, id],
            |row| row.get(0),
        )?;
        let mut rules: Vec<Reminder> = serde_json::from_str(&data)?;
        let entry = rules
            .iter_mut()
            .find(|r| r.id == rule && !r.done)
            .ok_or_else(|| anyhow::anyhow!("externalConflict"))?;
        entry.until = until;
        entry.done = until.is_none();
        self.db.execute(
            "UPDATE calendar_events SET reminders=? WHERE profile=? AND id=?",
            params![serde_json::to_string(&rules)?, profile, id],
        )?;
        Ok(Value::Null)
    }

    pub(super) fn save_event(&self, id: Option<String>, mut event: EventInput) -> Result<Value> {
        let tx = self
            .db
            .is_autocommit()
            .then(|| self.db.unchecked_transaction())
            .transpose()?;
        if let Some(key) = id.as_ref().filter(|key| {
            key.contains('@') || matches!(event.scope.as_deref(), Some("future" | "all"))
        }) {
            let scope = event.scope.clone().unwrap_or_else(|| "one".into());
            let result = self.change_series(key, Some(event), &scope)?;
            if let Some(tx) = tx {
                tx.commit()?;
            }
            return Ok(result);
        }
        if let Some(rule) = event.recurrence.take() {
            if let Some(key) = &id {
                self.delete_event(key)?;
            }
            let result = self.new_series(event, rule)?;
            if let Some(tx) = tx {
                tx.commit()?;
            }
            return Ok(result);
        }
        let update = id.is_some();
        let id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let count = event.occurrences.unwrap_or(1);
        let step = event.repeat_days.unwrap_or(1);
        ensure!(
            (1..=366).contains(&count) && (1..=365).contains(&step) && (!update || count == 1),
            "invalidEventRange"
        );
        if count > 1 {
            event.series = Some(Uuid::new_v4().to_string());
        }
        self.write_event(&id, event.clone(), update)?;

        for i in 1..count {
            let mut next = event.clone();
            let days = i64::from(step * i);
            next.start = shifted(&event.start, days)?;
            next.end = shifted(&event.end, days)?;
            shift_rules(next.reminders.get_or_insert_default(), days)?;
            self.write_event(&Uuid::new_v4().to_string(), next, false)?;
        }

        if update && event.apply_to_series {
            let profile = self.active_profile()?;
            let mut stmt = self.db.prepare(
                "SELECT id, CAST(julianday(date(start))-julianday(date(?1)) AS INTEGER),reminders
                 FROM calendar_events WHERE profile=?2 AND id!=?3
                 AND series=(SELECT series FROM calendar_events WHERE profile=?2 AND id=?3)",
            )?;
            let other = stmt
                .query_map(params![event.start, profile, id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            for (key, days, prior) in other {
                let mut rules = event.reminders.clone().unwrap_or_default();
                shift_rules(&mut rules, days)?;
                preserve_status(&mut rules, &prior)?;
                self.db.execute(
                    "UPDATE calendar_events SET reminders=? WHERE profile=? AND id=?",
                    params![serde_json::to_string(&rules)?, profile, key],
                )?;
            }
        }
        if let Some(tx) = tx {
            tx.commit()?;
        }
        Ok(json!(id))
    }

    // Older series consist of independent rows. Keep their IDs and actual spacing.
    pub(super) fn change_dated_events(
        &self,
        id: &str,
        change: Option<EventInput>,
        scope: &str,
    ) -> Result<Value> {
        ensure!(matches!(scope, "all" | "future"), "invalidArguments");
        let profile = self.active_profile()?;
        let mut stmt = self.db.prepare(
            "SELECT e.id, CAST(julianday(date(e.start))-julianday(date(base.start)) AS INTEGER)
             FROM calendar_events base JOIN calendar_events e
             ON e.profile=base.profile AND e.series=base.series
             WHERE base.profile=? AND base.id=? AND (? OR e.start>=base.start)",
        )?;
        let dates = stmt
            .query_map(params![profile, id, scope == "all"], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ensure!(!dates.is_empty(), "missingEvent");

        for (key, days) in dates {
            if let Some(mut event) = change.clone() {
                event.start = shifted(&event.start, days)?;
                event.end = shifted(&event.end, days)?;
                if let Some(rules) = &mut event.reminders {
                    shift_rules(rules, days)?;
                }
                self.write_event(&key, event, true)?;
            } else {
                self.delete_event(&key)?;
            }
        }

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

        let mut rules = event.reminders;
        if update {
            let (start, previous): (String, String) = self
                .db
                .query_row(
                    "SELECT start,reminders FROM calendar_events WHERE profile=? AND id=?",
                    params![profile, id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| anyhow::anyhow!("missingEvent"))?;

            if let Some(list) = &mut rules {
                preserve_status(list, &previous)?;
            } else {
                // Older clients and single-event MCP edits omit the reminder settings.
                rules = Some(serde_json::from_str(&previous)?);
            }
            if start != event.start {
                for rule in rules.iter_mut().flatten().filter(|r| r.at.is_none()) {
                    rule.until = None;
                    rule.done = false;
                }
            }
        }
        let rules = rules.unwrap_or_default();
        validate_rules(&rules)?;
        let reminders = serde_json::to_string(&rules)?;

        let sql = if update {
            "UPDATE calendar_events SET title=?1,description=?2,start=?3,end=?4,all_day=?5,color=?6,reminders=?9
             WHERE profile=?7 AND id=?8"
        } else {
            ensure!(
                event
                    .series
                    .as_ref()
                    .is_none_or(|s| Uuid::parse_str(s).is_ok()),
                "invalidToolData"
            );
            "INSERT INTO calendar_events(title,description,start,end,all_day,color,profile,id,reminders,series)
             VALUES(?,?,?,?,?,?,?,?,?,?)"
        };
        let mut fields: Vec<&dyn rusqlite::ToSql> = vec![
            &title,
            &event.description,
            &event.start,
            &event.end,
            &event.all_day,
            &event.color,
            &profile,
            &id,
            &reminders,
        ];
        if !update {
            fields.push(&event.series);
        }
        let count = self.db.execute(sql, fields.as_slice())?;
        ensure!(count == 1, "missingEvent");

        Ok(())
    }

    pub(super) fn delete_event(&self, id: &str) -> Result<Value> {
        if id.contains('@') {
            return self.change_series(id, None, "one");
        }
        let profile = self.active_profile()?;
        let count = self.db.execute(
            "DELETE FROM calendar_events WHERE profile=? AND id=?",
            [profile, id],
        )?;
        ensure!(count == 1, "missingEvent");

        Ok(Value::Null)
    }
}
