use anyhow::{ensure, Result};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashSet;

pub fn initial(language: &str) -> String {
    let names = match language {
        "en" => ["To do", "In progress", "Done"],
        _ => ["К выполнению", "В работе", "Готово"],
    };
    let columns = ["todo", "doing", "done"]
        .into_iter()
        .zip(names)
        .map(|(id, name)| json!({ "id": id, "name": name, "cards": [] }))
        .collect::<Vec<_>>();

    json!({ "version": 3, "nextNumber": 1, "columns": columns, "backlog": [], "links": [],"tags":[] })
        .to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Board {
    version: u32,
    next_number: u64,
    columns: Vec<Column>,
    backlog: Option<Vec<Card>>,
    links: Vec<Link>,
}

#[derive(Deserialize)]
struct Column {
    id: String,
    name: String,
    cards: Vec<Card>,
}

#[derive(Deserialize)]
struct Card {
    number: u64,
    title: String,
    #[serde(rename = "description")]
    _description: String,
    kind: String,
    priority: String,
    activity: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    kind: String,
    author: String,
    at: u64,
    value: String,
}

#[derive(Deserialize)]
struct Link {
    source: u64,
    target: u64,
    kind: String,
}

fn task_type(value: &str) -> bool {
    matches!(value, "task" | "bug" | "feature" | "improvement" | "story")
}

fn priority(value: &str) -> bool {
    matches!(value, "low" | "normal" | "high" | "critical")
}

impl Entry {
    fn valid(&self) -> bool {
        // Milliseconds since the epoch, within the JavaScript Date range.
        if self.at > 8_640_000_000_000_000 || self.author.trim().is_empty() {
            return false;
        }

        match self.kind.as_str() {
            "created" | "description" => true,
            "title" | "column" | "backlog" | "comment" => !self.value.trim().is_empty(),
            "type" => task_type(&self.value),
            "priority" => priority(&self.value),
            "linked" | "unlinked" => self.value.parse::<u64>().is_ok_and(|n| n > 0),
            _ => false,
        }
    }
}

pub fn validate(content: &str) -> Result<()> {
    let board: Board =
        serde_json::from_str(content).map_err(|_| anyhow::anyhow!("invalidBoard"))?;
    ensure!(
        matches!(
            (board.version, &board.backlog),
            (1, None) | (2 | 3, Some(_))
        ) && (1..=9_007_199_254_740_991).contains(&board.next_number),
        "invalidBoard"
    );
    if board.version == 3 {
        let v: serde_json::Value = serde_json::from_str(content)?;
        let mut tags = HashSet::new();
        for tag in v["tags"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("invalidBoard"))?
        {
            ensure!(
                tag["id"]
                    .as_str()
                    .is_some_and(|id| !id.is_empty() && tags.insert(id))
                    && tag["name"].is_string()
                    && tag["color"].is_string(),
                "invalidBoard"
            );
        }
        let cards = v["columns"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|c| c["cards"].as_array().unwrap())
            .chain(v["backlog"].as_array().unwrap())
            .collect::<Vec<_>>();
        ensure!(
            crate::documents::hierarchy(&cards)
                && cards
                    .iter()
                    .all(|c| c
                        .get("tags")
                        .is_none_or(|a| a.as_array().is_some_and(|items| items
                            .iter()
                            .all(|id| id.as_str().is_some_and(|id| tags.contains(id)))))),
            "invalidBoard"
        );
    }

    let mut columns = HashSet::new();
    let mut numbers = HashSet::new();

    for column in &board.columns {
        ensure!(
            !column.id.trim().is_empty()
                && columns.insert(&column.id)
                && !column.name.trim().is_empty(),
            "invalidBoard"
        );
    }

    for card in board
        .columns
        .iter()
        .flat_map(|column| &column.cards)
        .chain(board.backlog.iter().flatten())
    {
        ensure!(
            (1..board.next_number).contains(&card.number)
                && numbers.insert(card.number)
                && !card.title.trim().is_empty()
                && task_type(&card.kind)
                && priority(&card.priority)
                && card.activity.iter().all(Entry::valid),
            "invalidBoard"
        );
    }

    let mut pairs = HashSet::new();
    for link in &board.links {
        ensure!(
            matches!(link.kind.as_str(), "related" | "blocks")
                && numbers.contains(&link.source)
                && numbers.contains(&link.target)
                && link.source != link.target
                && pairs.insert((link.source.min(link.target), link.source.max(link.target))),
            "invalidBoard"
        );
    }

    Ok(())
}
