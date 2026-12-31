use anyhow::{ensure, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub fn initial(ext: &str, lang: &str) -> String {
    let en = lang == "en";
    let name = if en { "Title" } else { "Название" };
    let content = match ext {
        crate::files::NOTEBOOK => json!({"version":1,"blocks":[
            {"id":"first","kind":"formula","formula":"","unit":""}
        ]}),
        ".table.json" => json!({
            "version": 1,
            "columns": [{"id":"a", "kind":"text", "name":name, "width":220, "options":"", "formula":""}],
            "rows": [{"id":"1","cells":{}}]
        }),
        ".mind.json" => json!({
            "version": 1,
            "direction":"both",
            "nodes": [{
                "id":"root", "parent":"", "text": if en { "Main idea" } else { "Главная идея" },
                "color":"#3f756b", "icon":"", "notes":"", "size":18, "bold":true, "collapsed":false
            }]
        }),
        ".canvas.json" => json!({"version":1,"objects":[]}),
        ".gantt.json" => json!({"version":1,"nextNumber":1,"tasks":[],"links":[]}),
        ".erd.json" => json!({"version":1,"dialect":"Postgresql","tables":[]}),
        ".slides.json" => json!({
            "version":1, "ratio":"16:9",
            "slides":[{"id":"first", "background":"#ffffff", "notes":"", "objects":[]}]
        }),
        _ => unreachable!(),
    };

    content.to_string()
}

pub fn image(src: &str) -> bool {
    ["data:image/png;base64,", "data:image/jpeg;base64,"]
        .iter()
        .any(|prefix| {
            src.strip_prefix(prefix).is_some_and(|data| {
                !data.is_empty()
                    && data.len() <= 32 * 1024 * 1024
                    && data
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
            })
        })
}

pub fn color(value: &str) -> bool {
    value
        .strip_prefix('#')
        .is_some_and(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn texts(v: &Value, keys: &[&str]) -> bool {
    keys.iter().all(|k| v[k].is_string())
}

fn ids(items: &Value) -> Option<HashSet<&str>> {
    let mut all = HashSet::new();
    for v in items.as_array()? {
        let id = v["id"].as_str()?;
        if id.is_empty() || !all.insert(id) {
            return None;
        }
    }
    Some(all)
}

fn objects(list: &Value) -> Option<()> {
    ids(list)?;
    for o in list.as_array()? {
        if !matches!(
            o["kind"].as_str()?,
            "rect"
                | "ellipse"
                | "triangle"
                | "arrow"
                | "line"
                | "pen"
                | "marker"
                | "note"
                | "frame"
                | "text"
                | "code"
                | "grid"
                | "image"
                | "file"
        ) || !texts(o, &["text", "stroke", "fill", "group", "link", "src"])
            || !["x", "y", "width", "height", "angle", "size"]
                .iter()
                .all(|k| o[k].as_f64().is_some_and(|x| x.abs() < 1e7))
            || !color(o["stroke"].as_str()?)
            || !(o["fill"] == "none" || color(o["fill"].as_str()?))
            || !o["bold"].is_boolean()
            || !(1.0..=110.0).contains(&o["size"].as_f64()?)
            || o["width"].as_f64()? <= 0.0
            || o["height"].as_f64()? <= 0.0
        {
            return None;
        }
        if o["kind"] == "image" && !image(o["src"].as_str()?) {
            return None;
        }
        if let Some(points) = o.get("points") {
            points.as_str()?;
        }
    }
    Some(())
}

pub fn dates(task: &Value) -> bool {
    let day = |key: &str| task.get(key).map_or(Some(""), Value::as_str);
    let (Some(a), Some(b)) = (day("start"), day("due")) else {
        return false;
    };
    [a, b].iter().all(|s| {
        s.is_empty() || (s.len() == 10 && chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok())
    }) && (b.is_empty() || a <= b)
        && ["done", "milestone"]
            .iter()
            .all(|key| task.get(key).is_none_or(Value::is_boolean))
        && task
            .get("progress")
            .is_none_or(|v| v.as_u64().is_some_and(|n| n <= 100))
}

pub fn hierarchy(tasks: &[&Value]) -> bool {
    let mut parents = HashMap::new();
    for task in tasks {
        let Some(n) = task["number"].as_u64() else {
            return false;
        };
        let parent = match task.get("parent") {
            None => 0,
            Some(v) => match v.as_u64() {
                Some(p) => p,
                None => return false,
            },
        };
        if n == 0
            || !dates(task)
            || !task["title"].is_string()
            || parents.insert(n, parent).is_some()
        {
            return false;
        }
    }
    let mut checked = HashSet::new();
    for mut n in parents.keys().copied() {
        let mut path = HashSet::new();
        while n != 0 && !checked.contains(&n) {
            if !path.insert(n) {
                return false;
            }
            let Some(p) = parents.get(&n) else {
                return false;
            };
            n = *p;
        }
        checked.extend(path);
    }
    true
}

fn notebook(v: &Value) -> Option<()> {
    ids(&v["blocks"])?;
    for block in v["blocks"].as_array()? {
        match block["kind"].as_str()? {
            "text" if block["text"].is_string() => {}
            "formula" if texts(block, &["formula", "unit"]) => {}
            "plot"
                if texts(block, &["formula", "from", "to"])
                    && color(block["color"].as_str()?)
                    && block["degrees"].is_boolean() => {}
            "table" if block["name"].is_string() => {
                let rows = block["rows"].as_array()?;
                let width = rows.first()?.as_array()?.len();
                if width == 0
                    || !rows.iter().all(|row| {
                        row.as_array().is_some_and(|cells| {
                            cells.len() == width && cells.iter().all(Value::is_string)
                        })
                    })
                {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some(())
}

fn pdf(v: &Value) -> Option<()> {
    let data = STANDARD.decode(v["data"].as_str()?).ok()?;
    if !data.windows(5).take(1024).any(|w| w == b"%PDF-")
        || !data.windows(5).rev().any(|w| w == b"%%EOF")
    {
        return None;
    }
    let pages = v["pages"].as_array()?;
    let valid_page = |page: &Value| {
        page.as_u64()
            .is_some_and(|p| (1..=pages.len() as u64).contains(&p))
    };
    if !valid_page(&v["lastPage"]) {
        return None;
    }
    for page in pages {
        page["text"].as_str()?;
        if page["width"].as_f64()? <= 0.0 || page["height"].as_f64()? <= 0.0 {
            return None;
        }
    }

    ids(&v["bookmarks"])?;
    for bookmark in v["bookmarks"].as_array()? {
        if !valid_page(&bookmark["page"]) || bookmark["name"].as_str()?.trim().is_empty() {
            return None;
        }
    }

    ids(&v["marks"])?;
    for mark in v["marks"].as_array()? {
        let rects = mark["rects"].as_array()?;
        if !valid_page(&mark["page"])
            || !texts(mark, &["text", "comment"])
            || !color(mark["color"].as_str()?)
            || rects.is_empty()
        {
            return None;
        }
        for r in rects {
            for (position, size) in [("x", "width"), ("y", "height")] {
                let start = r[position].as_f64()?;
                let length = r[size].as_f64()?;
                if start < 0.0 || length <= 0.0 || start + length > 1.000001 {
                    return None;
                }
            }
        }
    }
    Some(())
}

fn valid(ext: &str, v: &Value) -> Option<()> {
    if v["version"] != 1 {
        return None;
    }
    match ext {
        crate::files::NOTEBOOK => return notebook(v),
        crate::files::PDF => return pdf(v),
        ".table.json" => {
            if ids(&v["columns"])?.is_empty() {
                return None;
            }
            ids(&v["rows"])?;
            for c in v["columns"].as_array()? {
                if !texts(c, &["name", "formula", "options"])
                    || !matches!(
                        c["kind"].as_str()?,
                        "text"
                            | "number"
                            | "money"
                            | "date"
                            | "check"
                            | "url"
                            | "choice"
                            | "multi"
                            | "formula"
                    )
                    || !(60..=900).contains(&c["width"].as_u64()?)
                {
                    return None;
                }
            }
            for r in v["rows"].as_array()? {
                if !r["cells"].as_object()?.values().all(Value::is_string) {
                    return None;
                }
            }
        }
        ".mind.json" => {
            let nodes = v["nodes"].as_array()?;
            let all = ids(&v["nodes"])?;
            if !matches!(v["direction"].as_str()?, "both" | "left" | "right")
                || !all.contains("root")
            {
                return None;
            }
            let mut links = HashMap::new();
            for n in nodes {
                if !texts(n, &["text", "color", "icon", "notes", "parent"])
                    || !n["size"].is_number()
                    || !n["collapsed"].is_boolean()
                {
                    return None;
                }
                links.insert(n["id"].as_str()?, n["parent"].as_str()?);
            }
            if links.get("root") != Some(&"") {
                return None;
            }
            for mut id in all {
                let mut depth = 0;
                while id != "root" {
                    id = links.get(id)?;
                    depth += 1;
                    if depth > 512 {
                        return None;
                    }
                }
            }
        }
        ".canvas.json" => objects(&v["objects"])?,
        ".slides.json" => {
            if ids(&v["slides"])?.is_empty() || !matches!(v["ratio"].as_str()?, "16:9" | "4:3") {
                return None;
            }
            for slide in v["slides"].as_array()? {
                if !texts(slide, &["notes", "background"]) || !color(slide["background"].as_str()?)
                {
                    return None;
                }
                objects(&slide["objects"])?;
            }
        }
        ".erd.json" => {
            ids(&v["tables"])?;
            if !matches!(v["dialect"].as_str()?, "Postgresql" | "MySQL" | "SQLite") {
                return None;
            }
            let mut fields = HashSet::new();
            for table in v["tables"].as_array()? {
                if !ids(&table["fields"])?
                    .into_iter()
                    .all(|id| fields.insert(id))
                {
                    return None;
                }
            }

            for t in v["tables"].as_array()? {
                if !texts(t, &["name", "comment"]) || !t["x"].is_number() || !t["y"].is_number() {
                    return None;
                }

                for f in t["fields"].as_array()? {
                    let target = f["ref"].as_str()?;
                    if (!target.is_empty() && (!fields.contains(target) || f["id"] == target))
                        || f.get("refGroup").is_some_and(|group| !group.is_string())
                        || f.get("refOrder").is_some_and(|order| !order.is_u64())
                    {
                        return None;
                    }
                    if !texts(
                        f,
                        &["name", "type", "comment", "default", "ref", "cardinality"],
                    ) || !["pk", "unique", "required", "index"]
                        .iter()
                        .all(|k| f[k].is_boolean())
                    {
                        return None;
                    }
                }
            }
        }
        ".gantt.json" => {
            let tasks = v["tasks"].as_array()?.iter().collect::<Vec<_>>();
            let next = v["nextNumber"].as_u64()?;
            if !(1..=9_007_199_254_740_991).contains(&next)
                || !hierarchy(&tasks)
                || tasks.iter().any(|t| t["number"].as_u64().unwrap() >= next)
            {
                return None;
            }
            let nums = tasks
                .iter()
                .map(|t| t["number"].as_u64().unwrap())
                .collect::<HashSet<_>>();
            let mut edges = HashMap::<u64, Vec<u64>>::new();
            let mut degrees = HashMap::<u64, usize>::new();
            for link in v["links"].as_array()? {
                let (a, b) = (link["source"].as_u64()?, link["target"].as_u64()?);
                if !nums.contains(&a) || !nums.contains(&b) || link["kind"] != "blocks" {
                    return None;
                }
                edges.entry(a).or_default().push(b);
                *degrees.entry(b).or_default() += 1;
            }
            let mut ready = nums
                .iter()
                .copied()
                .filter(|n| !degrees.contains_key(n))
                .collect::<Vec<_>>();
            let mut count = 0;
            while let Some(n) = ready.pop() {
                count += 1;
                for target in edges.get(&n).into_iter().flatten() {
                    let d = degrees.get_mut(target)?;
                    *d -= 1;
                    if *d == 0 {
                        ready.push(*target)
                    }
                }
            }
            if count != nums.len() {
                return None;
            }
        }
        _ => return None,
    }
    Some(())
}

pub fn validate(ext: &str, content: &str) -> Result<()> {
    ensure!(
        serde_json::from_str::<Value>(content)
            .ok()
            .and_then(|v| valid(ext, &v))
            .is_some(),
        "invalidDocument"
    );
    Ok(())
}
