use super::tools::{page, string};
use super::*;
use std::collections::HashSet;
use Action::*;

// A slide and an object within it each have their own ID namespace.
type HiddenLinks = BTreeMap<(String, String), String>;

fn inside(path: &str, root: &str) -> bool {
    root.is_empty() || path == root || path.strip_prefix(root).is_some_and(|s| s.starts_with('/'))
}

impl Access {
    fn folder(&self, folder: &str) -> Option<&Grant> {
        self.roots
            .iter()
            .filter(|(root, _)| inside(folder, root))
            .max_by_key(|(root, _)| root.len())
            .map(|(_, g)| g)
    }

    pub(super) fn allowed(&self, folder: &str, name: Option<&str>, act: Action) -> bool {
        self.folder(folder).is_some_and(|g| {
            g.allows(act)
                && name.is_none_or(|n| {
                    files::suffix(n).is_ok_and(|ext| g.formats.iter().any(|e| e == ext))
                })
        })
    }
}

fn initial(ext: &str, language: &str) -> String {
    match ext {
        files::MARKDOWN => String::new(),
        files::SEQUENCE => "sequenceDiagram".into(),
        files::BOARD => crate::board::initial(language),
        files::DIAGRAM => files::EMPTY_GRAPH.into(),
        _ => crate::documents::initial(ext, language),
    }
}

pub(super) fn example(ext: &str) -> Result<Value> {
    if ext == files::PDF {
        return Ok(
            json!({"version":1,"lastPage":1,"pages":[{"width":612,"height":792,"text":"Example"}],
            "bookmarks":[{"id":"b","name":"Start","page":1}],
            "marks":[{"id":"m","page":1,"text":"Example","comment":"Check","color":"#fff000",
            "rects":[{"x":0.1,"y":0.1,"width":0.25,"height":0.03}]}]}),
        );
    }
    let s = initial(ext, "en");
    if matches!(ext, files::MARKDOWN | files::SEQUENCE) {
        return Ok(json!(s));
    }
    let mut model: Value = serde_json::from_str(&s)?;
    match ext {
        files::NOTEBOOK => {
            model["blocks"] = json!([
                {"id":"a","kind":"text","text":"Distance"},
                {"id":"b","kind":"formula","formula":"s := 150 m","unit":"km"},
                {"id":"c","kind":"table","name":"A","rows":[["1","2"],["3","4"]]},
                {"id":"d","kind":"plot","formula":"x^2","from":"-5","to":"5","color":"#4285ee","degrees":false}
            ]);
        }
        files::DIAGRAM => {
            model["nodes"] = json!([{"id":"a","kind":"service","x":0,"y":0,"label":"App"},{"id":"b","kind":"database","x":260,"y":0,"label":"Data"}]);
            model["edges"] = json!([{"id":"e","source":"a","target":"b","label":"","bidirectional":false,"dashed":false}]);
        }
        files::BOARD => {
            model["nextNumber"] = json!(2);
            model["backlog"] = json!([{"number":1,"title":"First task","kind":"task","description":"","priority":"normal","parent":0,"progress":0,"activity":[],"tags":[]}]);
        }
        ".gantt.json" => {
            model["nextNumber"] = json!(2);
            model["tasks"] = json!([{"number":1,"title":"Plan","parent":0,"start":"2026-01-01","due":"2026-01-02","progress":0,"done":false,"milestone":false}]);
        }
        ".canvas.json" | ".slides.json" => {
            let objects = json!([{"id":"a","kind":"text","text":"Hello","x":60,"y":80,"width":200,"height":40,"angle":0,"size":20,"bold":false,"stroke":"#222222","fill":"none","group":"","link":"","src":""}]);
            if ext == ".canvas.json" {
                model["objects"] = objects;
            } else {
                model["slides"][0]["objects"] = objects;
            }
        }
        ".erd.json" => {
            model["tables"] = json!([{"id":"t","name":"projects","x":80,"y":60,"comment":"","fields":[{"id":"f","name":"id","type":"INTEGER","comment":"","default":"","ref":"","cardinality":"1:n","pk":true,"unique":false,"required":true,"index":false}]}]);
        }
        ".table.json" => model["rows"][0]["cells"]["a"] = json!("Hello"),
        _ => {}
    }
    Ok(model)
}

impl Session {
    fn root(&self) -> Result<PathBuf> {
        let root = self.store.directory.join(self.store.active_profile()?);
        files::checked(&root)?;
        Ok(root)
    }

    // Reject Windows short-name aliases and case variants before using path-based permissions.
    fn verify_folder(&self, folder: &str) -> Result<PathBuf> {
        let mut dir = self.root()?;
        if !folder.is_empty() {
            for part in folder.split('/') {
                let next = files::child(&dir, part)?;
                ensure!(
                    next.is_dir() && fs::read_dir(&dir)?.flatten().any(|e| e.file_name() == part),
                    "invalidPath"
                );
                dir = next;
            }
        }
        Ok(dir)
    }

    pub(super) fn check_branch(
        &self,
        a: &Access,
        path: &str,
        dest: Option<&str>,
        act: Action,
    ) -> Result<()> {
        ensure!(!path.is_empty(), "accessDenied");
        // Moving an ancestor must not change which rule governs a nested grant.
        ensure!(
            dest.is_none() || !a.roots.keys().any(|r| r != path && inside(r, path)),
            "accessDenied"
        );
        let mut pending = vec![(path.to_owned(), dest.map(str::to_owned))];
        while let Some((folder, target)) = pending.pop() {
            ensure!(
                a.allowed(&folder, None, act)
                    && target.as_ref().is_none_or(|d| a.allowed(d, None, Edit)),
                "accessDenied"
            );
            for entry in fs::read_dir(self.verify_folder(&folder)?)? {
                let entry = entry?;
                files::checked(&entry.path())?;
                let name = entry
                    .file_name()
                    .into_string()
                    .map_err(|_| anyhow::anyhow!("invalidPath"))?;
                files::valid_name(&name)?;
                if entry.file_type()?.is_dir() {
                    pending.push((
                        format!("{folder}/{name}"),
                        target.as_ref().map(|d| format!("{d}/{name}")),
                    ));
                } else {
                    ensure!(
                        entry.file_type()?.is_file()
                            && a.allowed(&folder, Some(&name), act)
                            && target
                                .as_ref()
                                .is_none_or(|d| a.allowed(d, Some(&name), Edit)),
                        "accessDenied"
                    );
                }
            }
        }
        Ok(())
    }

    // Only the three graphical formats contain document links. In particular,
    // a table cell named "link" is just user text.
    fn links(
        &self,
        a: &Access,
        ext: &str,
        data: &mut Value,
        restore: Option<&HiddenLinks>,
    ) -> Result<HiddenLinks> {
        let mut hidden = HiddenLinks::new();
        let mut visit = |parent: &str, list: &mut Value| -> Result<()> {
            for item in list.as_array_mut().into_iter().flatten() {
                let Some(link) = item["link"].as_str().filter(|s| !s.is_empty()) else {
                    continue;
                };
                let key = (parent.to_owned(), string(item, "id")?.to_owned());
                if link == "missing" {
                    // Preserve a hidden link when editing unrelated fields in the
                    // same object. Never substitute it into the caller's patch.
                    if let Some(original) = restore.and_then(|m| m.get(&key)) {
                        item["link"] = json!(original);
                    }
                    continue;
                }
                let readable = self
                    .store
                    .db
                    .query_row(
                        "SELECT folder,name FROM items WHERE profile=? AND uid=? AND name!=''",
                        params![self.store.active_profile()?, link],
                        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                    )
                    .optional()?
                    .is_some_and(|(path, n)| a.allowed(&path, Some(&n), Read));
                if !readable {
                    ensure!(restore.is_none(), "accessDenied");
                    hidden.insert(key, link.to_owned());
                    item["link"] = json!("missing");
                }
            }
            Ok(())
        };

        match ext {
            files::DIAGRAM | ".canvas.json" => {
                let key = if ext == files::DIAGRAM {
                    "nodes"
                } else {
                    "objects"
                };
                if let Some(list) = data.get_mut(key) {
                    visit("", list)?;
                }
            }
            ".slides.json" => {
                if let Some(slides) = data.get_mut("slides").and_then(Value::as_array_mut) {
                    for slide in slides {
                        let id = string(slide, "id")?.to_owned();
                        if let Some(list) = slide.get_mut("objects") {
                            visit(&id, list)?;
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(hidden)
    }

    pub(super) fn search_files(&mut self, a: &Access, q: &str) -> Result<Vec<Value>> {
        let mut hits = vec![];
        if !a.roots.values().any(|g| g.allows(Read)) {
            return Ok(hits);
        }
        let tree = self.execute(Request::List)?;
        for f in tree.as_array().unwrap() {
            let folder = string(f, "path")?;
            for doc in f["documents"].as_array().unwrap() {
                let name = string(doc, "name")?;
                if !a.allowed(folder, Some(name), Read) {
                    continue;
                }
                let content = self.store.read_draft(folder, name)?;
                let mut value = parse(name, string(&content, "content")?)?;
                if files::suffix(name)? == files::PDF {
                    value.as_object_mut().unwrap().remove("data");
                }
                self.links(a, files::suffix(name)?, &mut value, None)?;
                if name.to_lowercase().contains(q) || value.to_string().to_lowercase().contains(q) {
                    hits.push(json!({"folder":folder,"name":name,"uid":doc["uid"]}));
                }
            }
        }
        Ok(hits)
    }

    pub(super) fn workspace(
        &mut self,
        a: &Access,
        op: &str,
        act: Action,
        v: &Value,
        preview: bool,
    ) -> Result<Value> {
        let path = v["folder"].as_str().unwrap_or("");
        let folder = path.to_owned();
        if op == "list_workspace" {
            let query = v["query"].as_str().unwrap_or("").to_lowercase();
            let tree = self.execute(Request::List)?;
            let mut rows = vec![];
            for f in tree.as_array().unwrap() {
                let p = string(f, "path")?;
                if !inside(p, path) || !a.allowed(p, None, Read) {
                    continue;
                }
                let mut item = f.clone();
                item.as_object_mut().unwrap().remove("documents");
                if p.to_lowercase().contains(&query) {
                    rows.push(item);
                }
                for doc in f["documents"].as_array().unwrap() {
                    let n = string(doc, "name")?;
                    if a.allowed(p, Some(n), Read) && n.to_lowercase().contains(&query) {
                        let mut item = doc.clone();
                        item["folder"] = json!(p);
                        rows.push(item);
                    }
                }
            }
            return Ok(page(v, rows));
        }

        let name = v["name"].as_str().unwrap_or("").to_owned();
        let is_folder = op.ends_with("_folder");
        ensure!(
            a.allowed(path, (!is_folder).then_some(name.as_str()), act),
            "accessDenied"
        );
        let directory = self.verify_folder(path)?;
        if let Some(destination) = v["destination"].as_str() {
            ensure!(
                a.allowed(destination, (!is_folder).then_some(name.as_str()), Edit),
                "accessDenied"
            );
            // A move into a more permissive folder must not bypass the delete flag.
            ensure!(
                a.allowed(path, None, Delete) || !a.allowed(destination, None, Delete),
                "accessDenied"
            );
            self.verify_folder(destination)?;
        }

        match op {
            "create_folder" => {
                let target = files::joined((!path.is_empty()).then_some(path), &name);
                if preview {
                    files::valid_name(&name)?;
                    ensure!(!directory.join(&name).try_exists()?, "alreadyExists");
                    return Ok(json!({"folder":target}));
                }
                self.execute(Request::CreateFolder {
                    parent: (!folder.is_empty()).then_some(folder),
                    name,
                })?;
                return Ok(json!({"folder":target}));
            }
            "update_folder" => {
                let value = &v["value"];
                if preview {
                    return Ok(value.clone());
                }
                if let Some(pinned) = value["pinned"].as_bool() {
                    self.execute(Request::SetFolderPinned { folder, pinned })?;
                } else {
                    self.execute(Request::SetFolderPreferences {
                        folder,
                        preferences: serde_json::from_value(value.clone())?,
                    })?;
                }
                return Ok(json!({}));
            }
            "move_folder" | "delete_folder" => {
                let destination = v["destination"].as_str().filter(|s| !s.is_empty());
                let to = v["to"].as_str().unwrap_or("");
                let target = (act == Edit).then(|| files::joined(destination, to));
                self.check_branch(a, path, target.as_deref(), act)?;
                if preview {
                    return Ok(json!({"folder":target}));
                }
                if act == Delete {
                    self.execute(Request::DeleteFolder { name: folder })?;
                } else {
                    let root = self.root()?;
                    let profile = self.store.active_profile()?.to_owned();
                    let tx = self.store.db.transaction()?;
                    Catalog {
                        db: &tx,
                        profile: &profile,
                        root: &root,
                    }
                    .relocate_folder(path, destination, to)?;
                    tx.commit()?;
                }
                return Ok(json!({}));
            }
            _ => {}
        }
        let ext = files::suffix(&name)?;
        if act != Add {
            ensure!(
                fs::read_dir(&directory)?
                    .flatten()
                    .any(|e| e.file_name() == name.as_str()),
                "missingFile"
            );
        }

        if op == "move_document" {
            if preview {
                return Ok(json!({"folder":v["destination"],"name":v["to"]}));
            }
            let root = self.root()?;
            let profile = self.store.active_profile()?.to_owned();
            let tx = self.store.db.transaction()?;
            Catalog {
                db: &tx,
                profile: &profile,
                root: &root,
            }
            .relocate_document(
                path,
                &name,
                string(v, "destination")?,
                string(v, "to")?,
            )?;
            tx.commit()?;
            return Ok(json!({}));
        }
        if op == "delete_document" {
            if preview {
                return Ok(Value::Null);
            }
            self.execute(Request::DeleteDocument { folder, name })?;
            return Ok(json!({}));
        }

        ensure!(ext != files::PDF || act != Add, "invalidDocument");
        let mut pdf = None;
        let mut hidden = HiddenLinks::new();
        let mut data = if act == Add {
            let language = self.store.settings()?.language;
            parse(&name, &initial(ext, &language))?
        } else {
            let draft = self.store.read_draft(path, &name)?;
            let mut data = parse(&name, string(&draft, "content")?)?;
            if ext == files::PDF {
                let bytes = data.as_object_mut().unwrap().remove("data").unwrap();
                pdf = Some((bytes, data["pages"].clone()));
            }
            hidden = self.links(a, ext, &mut data, None)?;
            if act == Read {
                return Ok(json!({"uid":draft["uid"],"value":data}));
            }
            data
        };
        match op {
            "edit_task" => edit_task(&mut data, ext, v, &a.name)?,
            "patch_document" => {
                ensure!(data.is_object(), "invalidDocument");
                let patch = &v["patch"];
                ensure!(
                    patch.as_array().unwrap().len() <= 256
                        && patch.as_array().unwrap().iter().all(|p| matches!(
                            p["op"].as_str(),
                            Some("add" | "remove" | "replace" | "move")
                        )),
                    "invalidArguments"
                );
                let changes: json_patch::Patch = serde_json::from_value(patch.clone())?;
                json_patch::patch(&mut data, &changes)?;
            }
            _ if v.get("value").is_some() => data = v["value"].clone(),
            _ => {}
        }
        if ext == files::BOARD {
            check_cycles(&data)?;
        }
        if let Some((bytes, pages)) = pdf {
            ensure!(
                data["pages"] == pages && data.get("data").is_none(),
                "invalidDocument"
            );
            data["data"] = bytes;
        }
        self.links(a, ext, &mut data, Some(&hidden))?;
        let content = if matches!(ext, files::MARKDOWN | files::SEQUENCE) {
            data.as_str()
                .ok_or_else(|| anyhow::anyhow!("invalidDocument"))?
                .to_owned()
        } else {
            ensure!(data.is_object(), "invalidDocument");
            serde_json::to_string(&data)?
        };
        if preview {
            files::validate_content(&name, &content)?;
            if act == Add {
                ensure!(
                    !files::child(&directory, &name)?.try_exists()?,
                    "alreadyExists"
                );
            }
            return Ok(json!({"content":content}));
        }
        if act == Add {
            let uid = self.store.create_with_content(path, &name, &content)?;
            return Ok(json!({"uid":uid}));
        }
        self.execute(Request::Save {
            folder,
            name,
            content,
        })?;
        Ok(json!({}))
    }
}

fn parse(name: &str, raw: &str) -> Result<Value> {
    if matches!(files::suffix(name)?, files::MARKDOWN | files::SEQUENCE) {
        Ok(json!(raw))
    } else {
        Ok(serde_json::from_str(raw)?)
    }
}

fn check_cycles(data: &Value) -> Result<()> {
    let mut edges: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for edge in data["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["kind"] == "blocks")
    {
        let source = edge["source"].as_u64().unwrap_or(0);
        let target = edge["target"].as_u64().unwrap_or(0);
        let mut queue = vec![target];
        let mut visited = HashSet::new();
        while let Some(n) = queue.pop() {
            ensure!(n != source, "invalidBoard");
            if visited.insert(n) {
                queue.extend(edges.get(&n).into_iter().flatten());
            }
        }
        edges.entry(source).or_default().push(target);
    }
    Ok(())
}

fn edit_task(data: &mut Value, ext: &str, v: &Value, author: &str) -> Result<()> {
    ensure!(
        matches!(ext, files::BOARD | ".gantt.json"),
        "invalidDocument"
    );
    let board = ext == files::BOARD;
    if board && data["version"] != 3 {
        data["version"] = json!(3);
        data.as_object_mut()
            .unwrap()
            .entry("backlog")
            .or_insert(json!([]));
        data["tags"] = json!([]);
        for col in data["columns"].as_array_mut().unwrap() {
            for task in col["cards"].as_array_mut().unwrap() {
                task["tags"] = json!([]);
            }
        }
        for task in data["backlog"].as_array_mut().unwrap() {
            task["tags"] = json!([]);
        }
    }
    let number = v["number"].as_u64();
    let mut current = if board {
        "/backlog".to_owned()
    } else {
        "/tasks".into()
    };
    let mut task = if let Some(n) = number {
        let mut paths = vec![current.clone()];
        if board {
            paths.extend(
                (0..data["columns"].as_array().unwrap().len())
                    .map(|i| format!("/columns/{i}/cards")),
            );
        }
        let mut found = None;
        for path in paths {
            let items = data.pointer_mut(&path).unwrap().as_array_mut().unwrap();
            if let Some(i) = items.iter().position(|c| c["number"] == n) {
                current = path;
                found = Some((i, items.remove(i)));
                break;
            }
        }
        found.ok_or_else(|| anyhow::anyhow!("missingFile"))?
    } else {
        let n = data["nextNumber"].as_u64().unwrap();
        data["nextNumber"] = json!(n + 1);
        let mut card = json!({"number":n,"parent":0,"progress":0,"done":false,"milestone":false});
        if board {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis() as u64;
            card = json!({"number":n,"description":"","kind":"task","priority":"normal","tags":[],"activity":[{"kind":"created","at":now,"author":author,"value":""}]});
        }
        (usize::MAX, card)
    };
    for (field, val) in v["value"].as_object().unwrap() {
        ensure!(
            matches!(
                field.as_str(),
                "title"
                    | "parent"
                    | "progress"
                    | "due"
                    | "start"
                    | "milestone"
                    | "done"
                    | "description"
                    | "kind"
                    | "priority"
                    | "tags"
            ),
            "invalidArguments"
        );
        task.1[field] = val.clone();
    }
    let dest = match v["column"].as_str() {
        Some("") if board => "/backlog".into(),
        Some(id) if board => {
            let index = data["columns"]
                .as_array()
                .unwrap()
                .iter()
                .position(|c| c["id"] == id)
                .ok_or_else(|| anyhow::anyhow!("invalidBoard"))?;
            format!("/columns/{index}/cards")
        }
        _ => current.clone(),
    };
    let items = data.pointer_mut(&dest).unwrap().as_array_mut().unwrap();
    let pos = if dest == current {
        task.0.min(items.len())
    } else {
        items.len()
    };
    items.insert(pos, task.1);
    Ok(())
}
