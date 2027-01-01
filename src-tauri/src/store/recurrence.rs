use super::*;
use chrono::{Datelike, Days, NaiveDate, NaiveDateTime};
use std::collections::BTreeMap;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    frequency: String,
    interval: u32,
    #[serde(default)]
    weekdays: Vec<u32>,
    #[serde(default)]
    ordinal: i32,
    #[serde(default)]
    count: Option<u32>,
    #[serde(default)]
    until: Option<String>,
}
#[derive(Clone, Deserialize, Serialize)]
struct Series {
    id: String,
    rule: Rule,
    base: EventInput,
    exceptions: BTreeMap<String, Option<EventInput>>,
    #[serde(default)]
    delivery: BTreeMap<String, Value>,
}
fn date(s: &str) -> Result<NaiveDate> {
    let d = NaiveDate::parse_from_str(s, "%Y-%m-%d")?;
    ensure!(
        (1..=9999).contains(&d.year()) && d.to_string() == s,
        "invalidEventRange"
    );
    Ok(d)
}
fn day(s: &str) -> Result<NaiveDate> {
    date(s.get(..10).unwrap_or_default())
}
fn shift(s: &str, n: i64) -> Result<String> {
    let time = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")?
        .checked_add_signed(chrono::Duration::days(n))
        .ok_or_else(|| anyhow::anyhow!("invalidEventRange"))?;
    ensure!((1..=9999).contains(&time.year()), "invalidEventRange");
    Ok(time.format("%Y-%m-%dT%H:%M").to_string())
}
impl Rule {
    fn validate(&self) -> Result<()> {
        ensure!(
            matches!(self.frequency.as_str(), "day" | "week" | "month" | "year")
                && (1..=999).contains(&self.interval)
                && (-1..=5).contains(&self.ordinal)
                && self.weekdays.len() <= 7
                && self.weekdays.iter().all(|n| (1..=7).contains(n))
                && self.count.is_none_or(|n| (1..=100000).contains(&n))
                && (self.count.is_none() || self.until.is_none()),
            "invalidEventRange"
        );
        if let Some(end) = &self.until {
            date(end)?;
        }
        Ok(())
    }
    fn matches(&self, start: NaiveDate, d: NaiveDate) -> bool {
        let n = self.interval as i64;
        let delta = (d - start).num_days();
        let wd = d.weekday().number_from_monday();
        match self.frequency.as_str() {
            "day" => delta % n == 0,
            "week" => {
                (delta + i64::from(start.weekday().num_days_from_monday())) / 7 % n == 0
                    && if self.weekdays.is_empty() {
                        wd == start.weekday().number_from_monday()
                    } else {
                        self.weekdays.contains(&wd)
                    }
            }
            "month" => {
                let months =
                    (d.year() - start.year()) * 12 + d.month() as i32 - start.month() as i32;
                i64::from(months) % n == 0
                    && if self.ordinal == 0 {
                        d.day() == start.day()
                    } else {
                        wd == start.weekday().number_from_monday()
                            && (if self.ordinal == -1 {
                                d.checked_add_days(Days::new(7))
                                    .is_none_or(|v| v.month() != d.month())
                            } else {
                                (d.day0() / 7 + 1) as i32 == self.ordinal
                            })
                    }
            }
            _ => {
                i64::from(d.year() - start.year()) % n == 0
                    && d.month() == start.month()
                    && d.day() == start.day()
            }
        }
    }
    fn dates(
        &self,
        start: NaiveDate,
        from: NaiveDate,
        through: NaiveDate,
        limit: usize,
    ) -> Result<Vec<NaiveDate>> {
        self.validate()?;
        let end = if let Some(end) = &self.until {
            through.min(date(end)?)
        } else {
            through
        };
        let first = if self.count.is_some() {
            start
        } else {
            start.max(from)
        };
        Ok(first
            .iter_days()
            .take_while(|d| *d <= end)
            .filter(|d| self.matches(start, *d))
            .take(self.count.unwrap_or(u32::MAX) as usize)
            .filter(|d| *d >= from)
            .take(limit)
            .collect())
    }
}
pub(super) fn preview(start: &str, rule: Rule) -> Result<Value> {
    let d = day(start)?;
    let dates = rule.dates(d, d, date("9999-12-31")?, 6)?;
    ensure!(!dates.is_empty(), "invalidEventRange");
    Ok(json!(dates
        .into_iter()
        .map(|d| d.to_string())
        .collect::<Vec<_>>()))
}
fn validate_event(e: &EventInput) -> Result<()> {
    personal::check_range(&e.start, &e.end, e.all_day)?;
    ensure!(
        !e.title.trim().is_empty()
            && !e.title.chars().any(char::is_control)
            && crate::documents::color(&e.color),
        "invalidEvent"
    );
    personal::validate_rules(e.reminders.as_deref().unwrap_or_default())
}
pub(super) fn validate(v: &Value) -> Result<()> {
    let s: Series = serde_json::from_value(v.clone())?;
    Uuid::parse_str(&s.id)?;
    validate_event(&s.base)?;
    s.rule.validate()?;
    for (key, event) in &s.exceptions {
        date(key)?;
        if let Some(e) = event {
            validate_event(e)?;
        }
    }
    for (key, v) in &s.delivery {
        date(key)?;
        personal::validate_rules(&serde_json::from_value::<Vec<personal::Reminder>>(
            v.clone(),
        )?)?;
    }
    Ok(())
}
impl Series {
    fn occurrence(&self, d: NaiveDate) -> Result<Option<EventInput>> {
        let key = d.to_string();
        let mut e = match self.exceptions.get(&key) {
            Some(Some(v)) => v.clone(),
            Some(None) => return Ok(None),
            None => {
                let n = (d - day(&self.base.start)?).num_days();
                let mut e = self.base.clone();
                e.start = shift(&e.start, n)?;
                e.end = shift(&e.end, n)?;
                personal::shift_rules(e.reminders.get_or_insert_default(), n)?;
                e
            }
        };
        if let Some(delivery) = self.delivery.get(&key) {
            personal::preserve_status(e.reminders.get_or_insert_default(), &delivery.to_string())?;
        }
        Ok(Some(e))
    }
    fn row(&self, d: NaiveDate, e: &EventInput) -> Value {
        json!({"id":format!("{}@{}",self.id,d),"series":self.id,"original":d.to_string(),"recurrence":self.rule,
        "exception":self.exceptions.contains_key(&d.to_string()),"hasExceptions":!self.exceptions.is_empty(),
        "start":e.start,"end":e.end,"title":e.title,"description":e.description,"color":e.color,"allDay":e.all_day,"reminders":e.reminders})
    }
}
impl Store {
    fn series_rows(&self) -> Result<Vec<Series>> {
        Ok(serde_json::from_value(
            self.list_records("calendar_rules")?,
        )?)
    }
    fn find_series(&self, id: &str) -> Result<(Series, NaiveDate)> {
        let (key, day_key) = id
            .split_once('@')
            .ok_or_else(|| anyhow::anyhow!("missingEvent"))?;
        let d = date(day_key)?;
        let s = self
            .series_rows()?
            .into_iter()
            .find(|r| r.id == key)
            .ok_or_else(|| anyhow::anyhow!("missingEvent"))?;
        ensure!(
            !s.rule.dates(day(&s.base.start)?, d, d, 1)?.is_empty(),
            "missingEvent"
        );
        Ok((s, d))
    }
    pub(super) fn series_events(
        &self,
        start: &str,
        end: &str,
        reminders: bool,
    ) -> Result<Vec<Value>> {
        let mut rows = vec![];
        for s in self.series_rows()? {
            let anchor = day(&s.base.start)?;
            let span = (day(&s.base.end)? - anchor).num_days();
            let from = day(start)?
                .checked_sub_signed(chrono::Duration::days(span))
                .unwrap_or(anchor);
            let mut days = s.rule.dates(anchor, from, day(end)?, 100001)?;
            ensure!(days.len() <= 100000, "invalidEventRange");
            for k in s.exceptions.keys() {
                let d = date(k)?;
                if d < from || d > day(end)? {
                    days.push(d);
                }
            }
            for d in days {
                if let Some(e) = s.occurrence(d)? {
                    if e.start.as_str() < end
                        && e.end.as_str() > start
                        && (!reminders
                            || e.reminders
                                .as_ref()
                                .is_some_and(|v| v.iter().any(|r| !r.done)))
                    {
                        rows.push(s.row(d, &e));
                    }
                }
            }
        }
        Ok(rows)
    }
    pub(super) fn series_index(&self, exceptions_only: bool) -> Result<Value> {
        let mut out = vec![];
        for s in self.series_rows()? {
            let first = day(&s.base.start)?;
            if !exceptions_only {
                for d in s
                    .rule
                    .dates(first, first, date("9999-12-31")?, s.exceptions.len() + 1)?
                {
                    if !s.exceptions.contains_key(&d.to_string()) {
                        if let Some(e) = s.occurrence(d)? {
                            out.push(s.row(d, &e));
                        }
                        break;
                    }
                }
            }
            for (key, e) in &s.exceptions {
                let mut row = s.row(date(key)?, e.as_ref().unwrap_or(&s.base));
                row["cancelled"] = json!(e.is_none());
                if exceptions_only || e.is_some() {
                    out.push(row);
                }
            }
        }
        Ok(json!(out))
    }
    pub(super) fn new_series(&self, mut e: EventInput, rule: Rule) -> Result<Value> {
        let id = Uuid::new_v4().to_string();
        let start = day(&e.start)?;
        let first = rule
            .dates(start, start, date("9999-12-31")?, 1)?
            .first()
            .copied()
            .ok_or_else(|| anyhow::anyhow!("invalidEventRange"))?;
        e.recurrence = None;
        e.series = None;
        e.scope = None;
        let s = Series {
            id: id.clone(),
            base: e,
            rule,
            exceptions: BTreeMap::new(),
            delivery: BTreeMap::new(),
        };
        self.write_record("calendar_rules", serde_json::to_value(s)?, true)?;
        Ok(json!(format!("{id}@{first}")))
    }
    pub(super) fn change_series(
        &self,
        id: &str,
        mut change: Option<EventInput>,
        scope: &str,
    ) -> Result<Value> {
        let tx = self
            .db
            .is_autocommit()
            .then(|| self.db.unchecked_transaction())
            .transpose()?;
        if !id.contains('@') {
            let result = self.change_dated_events(id, change, scope)?;
            if let Some(tx) = tx {
                tx.commit()?;
            }
            return Ok(result);
        }

        let (mut s, d) = self.find_series(id)?;
        let key = d.to_string();
        let mut result = json!(id);
        let mut remove = false;
        if scope == "restore" {
            s.exceptions.remove(&key);
            s.delivery.remove(&key);
        } else if scope == "one" {
            let prev = s
                .occurrence(d)?
                .ok_or_else(|| anyhow::anyhow!("missingEvent"))?;
            if let Some(e) = &mut change {
                e.scope = None;
                e.recurrence = None;
                if e.reminders.is_none() {
                    e.reminders = prev.reminders.clone();
                }
                personal::preserve_status(
                    e.reminders.get_or_insert_default(),
                    &json!(prev.reminders.unwrap_or_default()).to_string(),
                )?;
                if e.start != prev.start {
                    for r in e.reminders.iter_mut().flatten().filter(|r| r.at.is_none()) {
                        r.done = false;
                        r.until = None;
                    }
                }
            }
            s.delivery.remove(&key);
            s.exceptions.insert(key, change);
        } else {
            ensure!(matches!(scope, "future" | "all"), "invalidArguments");
            let anchor = day(&s.base.start)?;
            let prior = s.rule.dates(anchor, anchor, d, 100001)?.len() - 1;
            let split = scope == "future" && prior > 0;
            let mut next = s.clone();
            if split {
                s.rule.until = Some(d.pred_opt().unwrap().to_string());
                s.rule.count = None;
                s.exceptions.retain(|k, _| k < &key);
                s.delivery.retain(|k, _| k < &key);
                next.id = Uuid::new_v4().to_string();
                next.exceptions.retain(|k, _| k >= &key);
                next.delivery.retain(|k, _| k >= &key);
            }
            if let Some(mut e) = change {
                let mut rule = e.recurrence.take().unwrap_or_else(|| next.rule.clone());
                if split && rule.count == next.rule.count {
                    rule.count = rule.count.map(|n| n - prior as u32);
                }
                if !split {
                    let delta = (anchor - d).num_days();
                    e.start = shift(&e.start, delta)?;
                    e.end = shift(&e.end, delta)?;
                    personal::shift_rules(e.reminders.get_or_insert_default(), delta)?;
                }
                e.scope = None;
                e.series = None;
                if s.base.start.get(11..) != e.start.get(11..) {
                    for rules in next.delivery.values_mut() {
                        if let Some(items) = rules.as_array_mut() {
                            items.retain(|r| r["at"].is_string());
                        }
                    }
                }
                next.base = e;
                next.rule = rule;
                let start = day(&next.base.start)?;
                let first = next
                    .rule
                    .dates(start, start, date("9999-12-31")?, 1)?
                    .first()
                    .copied()
                    .ok_or_else(|| anyhow::anyhow!("invalidEventRange"))?;
                for k in next.exceptions.keys() {
                    let old = date(k)?;
                    ensure!(
                        !next.rule.dates(start, old, old, 1)?.is_empty(),
                        "externalConflict"
                    );
                }
                result = json!(format!("{}@{}", next.id, first));
                if split {
                    self.write_record("calendar_rules", serde_json::to_value(next)?, true)?;
                } else {
                    s = next;
                }
            } else if !split {
                remove = true;
            }
        }
        if remove {
            self.delete_record("calendar_rules", &s.id)?;
        } else {
            self.save_record("calendar_rules", serde_json::to_value(s)?)?;
        }
        if let Some(tx) = tx {
            tx.commit()?;
        }
        Ok(result)
    }
    pub(super) fn resolve_series(&self, id: &str, rule: &str, until: Option<u64>) -> Result<Value> {
        let (mut s, d) = self.find_series(id)?;
        let mut e = s
            .occurrence(d)?
            .ok_or_else(|| anyhow::anyhow!("missingEvent"))?;
        let entry = e
            .reminders
            .iter_mut()
            .flatten()
            .find(|r| r.id == rule && !r.done)
            .ok_or_else(|| anyhow::anyhow!("externalConflict"))?;
        entry.done = until.is_none();
        entry.until = until;
        s.delivery.insert(d.to_string(), json!(e.reminders));
        self.save_record("calendar_rules", serde_json::to_value(s)?)
    }
}
