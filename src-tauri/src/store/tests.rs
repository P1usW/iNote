use super::*;
use std::io::Write;
use tempfile::tempdir;
use zip::{write::SimpleFileOptions, ZipWriter};

fn call(store: &mut Store, input: Value) -> Result<Value> {
    let active = store.active.clone();
    store.run(active.as_deref(), serde_json::from_value(input)?, None)
}

fn login(store: &mut Store, name: &str) -> String {
    call(store, json!({"op":"login","login":name})).unwrap()["active"]
        .as_str()
        .unwrap()
        .into()
}

fn populate(store: &mut Store) {
    for name in ["Проект", "Empty"] {
        call(store, json!({"op":"createFolder","name":name})).unwrap();
    }

    for name in ["A.md", "Map.inote.json", "Tasks.todo.json"] {
        call(
            store,
            json!({"op":"createDocument","folder":"Проект","name":name}),
        )
        .unwrap();
    }
    call(
        store,
        json!({"op":"save","folder":"Проект","name":"A.md","content":"# Ёж\r\n"}),
    )
    .unwrap();
}

#[test]
fn profiles_persist_isolate_and_delete() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    assert_eq!(store.snapshot()?["settings"]["uiSounds"], true);

    let alice = login(&mut store, " Алиса ");
    populate(&mut store);
    call(
        &mut store,
        json!({
            "op": "settings",
            "settings": {
                "remember": true,
                "language": "en",
                "theme": "dark",
                "fullscreen": true,
            },
        }),
    )?;
    drop(store);
    let mut store = Store::open(temp.path().join("app"))?;
    assert_eq!(store.active.as_ref(), Some(&alice));
    assert!(store.settings()?.fullscreen);
    assert!(store.settings()?.ui_sounds);
    assert!(!store.settings()?.auto_check_updates);

    let mut settings = store.snapshot()?["settings"].clone();
    settings["autoCheckUpdates"] = json!(true);
    settings["uiSounds"] = json!(false);
    call(&mut store, json!({"op":"settings","settings":settings}))?;
    let restored = Store::open(temp.path().join("app"))?.settings()?;
    assert!(restored.auto_check_updates);
    assert!(!restored.ui_sounds);

    call(&mut store, json!({"op":"logout"}))?;
    assert!(Store::open(temp.path().join("app"))?.active.is_none());

    let bob = login(&mut store, "Bob");
    assert_eq!(call(&mut store, json!({"op":"list"}))?, json!([]));
    assert!(store.run(Some(&alice), Request::Clear, None).is_err());
    populate(&mut store);
    call(&mut store, json!({"op":"clear"}))?;
    assert!(store.directory.join(&bob).is_dir());
    call(&mut store, json!({"op":"logout"}))?;
    assert_eq!(login(&mut store, "АЛИСА"), alice);
    assert_eq!(
        call(
            &mut store,
            json!({"op":"read","folder":"Проект","name":"A.md"})
        )?,
        "# Ёж\r\n"
    );
    call(&mut store, json!({"op":"logout"}))?;
    call(&mut store, json!({"op":"deleteProfile","id":alice}))?;
    assert!(!store.directory.join(alice).exists());
    assert!(store.directory.join(bob).exists());
    Ok(())
}

#[test]
fn pins_and_creation_order_survive_saves_renames_and_restart() -> Result<()> {
    let temp = tempdir()?;
    let path = temp.path().join("app");
    let mut store = Store::open(path.clone())?;
    let id = login(&mut store, "Alice");
    populate(&mut store);

    // Fixed dates make creation order independent of the test clock.
    store
        .db
        .execute("UPDATE items SET created=10 WHERE profile=?", [&id])?;
    store.db.execute(
        "UPDATE items SET created=20 WHERE folder='Empty' OR name='Tasks.todo.json'",
        [],
    )?;
    store.db.execute(
        "UPDATE items SET created=NULL WHERE name='Map.inote.json'",
        [],
    )?;
    let list = call(&mut store, json!({"op":"list"}))?;
    assert_eq!(list[0]["name"], "Empty");
    assert_eq!(
        list[1]["documents"],
        json!(["Tasks.todo.json", "A.md", "Map.inote.json"])
    );

    call(
        &mut store,
        json!({"op":"setFolderPinned","folder":"Проект","pinned":true}),
    )?;
    call(
        &mut store,
        json!({"op":"renameFolder","name":"Проект","to":"Work"}),
    )?;
    call(
        &mut store,
        json!({"op":"save","folder":"Work","name":"A.md","content":"Привет"}),
    )?;
    call(
        &mut store,
        json!({"op":"renameDocument","folder":"Work","name":"A.md","to":"Notes.md"}),
    )?;
    drop(store);

    let mut store = Store::open(path)?;
    login(&mut store, "Alice");
    let list = call(&mut store, json!({"op":"list"}))?;
    assert_eq!(
        list[0],
        json!({"name":"Work","pinned":true,"documents":["Tasks.todo.json","Notes.md","Map.inote.json"]})
    );
    let item = call(
        &mut store,
        json!({"op":"properties","folder":"Work","name":"Notes.md"}),
    )?;
    assert_eq!(item["createdAt"], 10);
    assert_eq!(item["size"], "Привет".len());
    assert_eq!(item["fileCount"], 1);
    assert_eq!(
        item["path"],
        json!(store.directory.join(&id).join("Work").join("Notes.md"))
    );

    let empty = call(&mut store, json!({"op":"properties","folder":"Empty"}))?;
    assert_eq!(empty["fileCount"], 0);
    assert_eq!(empty["size"], 0);
    let work = call(&mut store, json!({"op":"properties","folder":"Work"}))?;
    assert_eq!(work["fileCount"], 3);
    let dir = store.directory.join(&id).join("Work");
    let expected_size = fs::metadata(dir.join("Notes.md"))?.len()
        + fs::metadata(dir.join("Tasks.todo.json"))?.len()
        + fs::metadata(dir.join("Map.inote.json"))?.len();
    assert_eq!(work["size"], expected_size);
    call(
        &mut store,
        json!({"op":"setFolderPinned","folder":"Empty","pinned":true}),
    )?;
    assert_eq!(call(&mut store, json!({"op":"list"}))?[0]["name"], "Empty");
    call(
        &mut store,
        json!({"op":"setFolderPinned","folder":"Empty","pinned":false}),
    )?;
    assert_eq!(call(&mut store, json!({"op":"list"}))?[0]["name"], "Work");

    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "Bob");
    call(&mut store, json!({"op":"createFolder","name":"Work"}))?;
    assert_eq!(call(&mut store, json!({"op":"list"}))?[0]["pinned"], false);
    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "Alice");
    call(&mut store, json!({"op":"deleteFolder","name":"Work"}))?;
    call(&mut store, json!({"op":"createFolder","name":"Work"}))?;
    assert_eq!(call(&mut store, json!({"op":"list"}))?[0]["pinned"], false);
    Ok(())
}

#[test]
fn selected_folder_zip_preserves_existing_downloads_and_imports() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    let id = login(&mut store, "Alice");
    populate(&mut store);
    let download = |store: &mut Store, folder: &str| {
        store.run(
            Some(&id),
            Request::ExportFolder {
                folder: folder.into(),
            },
            Some(temp.path()),
        )
    };

    fs::write(temp.path().join("Проект.zip"), b"existing")?;
    assert_eq!(download(&mut store, "Проект")?, "Проект (2).zip");
    assert_eq!(download(&mut store, "Проект")?, "Проект (3).zip");
    assert_eq!(fs::read(temp.path().join("Проект.zip"))?, b"existing");
    assert_eq!(download(&mut store, "Empty")?, "Empty.zip");

    call(&mut store, json!({"op":"clear"}))?;
    store.run(
        Some(&id),
        Request::ImportZip,
        Some(&temp.path().join("Проект (2).zip")),
    )?;
    let list = call(&mut store, json!({"op":"list"}))?;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["documents"].as_array().unwrap().len(), 3);
    store.run(
        Some(&id),
        Request::ImportZip,
        Some(&temp.path().join("Empty.zip")),
    )?;
    assert_eq!(
        call(&mut store, json!({"op":"properties","folder":"Empty"}))?["fileCount"],
        0
    );
    Ok(())
}

#[test]
fn archive_round_trip_conflicts_and_rollback() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    let id = login(&mut store, "One");
    let root = store.directory.join(id);
    populate(&mut store);

    let diagram = example_diagram();
    let board = example_board();
    call(
        &mut store,
        json!({"op":"save","folder":"Проект","name":"Tasks.todo.json","content":board.to_string()}),
    )?;
    call(
        &mut store,
        json!({"op":"save","folder":"Проект","name":"Map.inote.json","content":diagram.to_string()}),
    )?;

    let archive_path = temp.path().join("export.zip");
    let active = store.active.clone();
    store.run(active.as_deref(), Request::ExportZip, Some(&archive_path))?;
    call(&mut store, json!({"op":"logout"}))?;
    let other_id = login(&mut store, "Two");
    let other = store.directory.join(&other_id);

    for _ in 0..3 {
        store.run(Some(&other_id), Request::ImportZip, Some(&archive_path))?;
    }

    assert!(other.join("Empty").is_dir());
    assert_eq!(
        fs::read(other.join("Проект/A (3).md"))?,
        fs::read(root.join("Проект/A.md"))?
    );
    let imported = call(
        &mut store,
        json!({"op":"read","folder":"Проект","name":"Map (2).inote.json"}),
    )?;
    assert_eq!(imported, diagram.to_string());
    assert_eq!(
        call(
            &mut store,
            json!({"op":"read","folder":"Проект","name":"Tasks (3).todo.json"})
        )?,
        board.to_string()
    );

    let mut zip = ZipWriter::new(fs::File::create(&archive_path)?);
    for (name, data) in [("New/first.md", "ok"), ("New/map.inote.json", "{}")] {
        zip.start_file(name, SimpleFileOptions::default())?;
        zip.write_all(data.as_bytes())?;
    }
    zip.finish()?;

    assert!(store
        .run(Some(&other_id), Request::ImportZip, Some(&archive_path))
        .is_err());
    assert!(!other.join("New").exists());
    Ok(())
}

fn example_diagram() -> Value {
    json!({
        "version": 2,
        "nodes": [
            {"id":"a","kind":"apiGateway","label":"API","x":10,"y":0,"groupId":"g"},
            {"id":"b","kind":"worker","label":"Воркер","x":230,"y":0},
            {"id":"t","kind":"text","label":"HTTP\nзаказ создан","x":10,"y":100,"groupId":"g",
             "textStyle":{"font":"Courier New","size":"XL","align":"right","color":"#3f72Ab"}},
            {"id":"g","kind":"group","label":"Вход","x":-8,"y":-44}
        ],
        "edges":[{"id":"e","source":"a","target":"b","label":"HTTPS","dashed":true,"bidirectional":true}],
        "viewport":{"x":-20,"y":80,"zoom":1.5}
    })
}

fn example_board() -> Value {
    let mut board: Value = serde_json::from_str(&crate::board::initial("en")).unwrap();
    board["nextNumber"] = json!(3);
    board["columns"][0]["cards"] = json!([{
        "number": 2, "title": "Second", "description": "# From note\n\nDetails", "kind": "bug",
        "priority": "high", "activity": [
            {"kind": "created", "author": "One", "at": 1000, "value": ""},
            {"kind": "comment", "author": "One", "at": 2000, "value": "Fixed"}
        ]
    }]);
    board["backlog"] = json!([{
        "number": 1, "title": "First", "description": "", "kind": "feature", "priority": "normal", "activity": []
    }]);
    board["links"] = json!([{"source": 1, "target": 2, "kind": "blocks"}]);
    board
}

#[test]
fn board_file_lifecycle_and_profile_isolation() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    let alice = login(&mut store, "Alice");
    populate(&mut store);
    let read = json!({"op":"read","folder":"Проект","name":"Tasks.todo.json"});
    let fresh = call(&mut store, read.clone())?;
    let board: Value = serde_json::from_str(fresh.as_str().unwrap())?;
    assert_eq!(board["columns"][0]["name"], "К выполнению");
    assert_eq!(board["columns"].as_array().unwrap().len(), 3);
    assert_eq!(board["version"], 2);
    assert_eq!(board["backlog"], json!([]));

    let data = example_board().to_string();
    let save = json!({"op":"save","folder":"Проект","name":"Tasks.todo.json","content":data});
    call(&mut store, save.clone())?;
    assert_eq!(call(&mut store, read.clone())?, data);
    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "Bob");
    populate(&mut store);
    assert!(store
        .run(Some(&alice), serde_json::from_value(save)?, None)
        .is_err());
    assert_eq!(call(&mut store, read)?, fresh);

    call(
        &mut store,
        json!({"op":"renameDocument","folder":"Проект","name":"Tasks.todo.json","to":"Sprint.todo.json"}),
    )?;
    let list = call(&mut store, json!({"op":"list"}))?;
    assert!(list
        .as_array()
        .unwrap()
        .iter()
        .any(|folder| folder["name"] == "Проект"
            && folder["documents"]
                .as_array()
                .unwrap()
                .contains(&json!("Sprint.todo.json"))));
    call(
        &mut store,
        json!({"op":"deleteDocument","folder":"Проект","name":"Sprint.todo.json"}),
    )?;
    assert!(call(
        &mut store,
        json!({"op":"read","folder":"Проект","name":"Sprint.todo.json"})
    )
    .is_err());
    Ok(())
}

#[test]
fn board_rejects_invalid_cards_and_links() {
    for (pointer, value) in [
        ("/version", json!(3)),
        ("/backlog", Value::Null),
        ("/backlog/0/title", json!(" ")),
        ("/nextNumber", json!(2)),
        ("/columns/0/id", json!("doing")),
        ("/columns/0/cards/0/number", json!(1)),
        ("/columns/0/cards/0/kind", json!("other")),
        ("/columns/0/cards/0/priority", json!("other")),
        ("/columns/0/cards/0/title", json!(" ")),
        ("/columns/0/cards/0/activity/1/kind", json!("other")),
        ("/links/0/source", json!(2)),
        ("/links/0/target", json!(3)),
        (
            "/links",
            json!([{"source":1,"target":2,"kind":"related"},{"source":2,"target":1,"kind":"related"}]),
        ),
    ] {
        let mut board = example_board();
        *board.pointer_mut(pointer).unwrap() = value;
        assert!(
            files::validate_content("Tasks.todo.json", &board.to_string()).is_err(),
            "{pointer}"
        );
    }
}

#[test]
fn legacy_board_opens_and_saves_with_only_backlog_cards() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    let id = login(&mut store, "One");
    populate(&mut store);
    let path = store.directory.join(id).join("Проект/Tasks.todo.json");
    let read = json!({"op":"read","folder":"Проект","name":"Tasks.todo.json"});
    let mut board = example_board();
    board["columns"][1]["cards"] = board.as_object_mut().unwrap().remove("backlog").unwrap();
    board["version"] = json!(1);
    fs::write(&path, board.to_string())?;
    assert_eq!(call(&mut store, read.clone())?, board.to_string());

    let cards: Vec<_> = board["columns"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|column| column["cards"].as_array().unwrap().iter().cloned())
        .collect();
    board["columns"] = json!([]);
    board["backlog"] = json!(cards);
    board["version"] = json!(2);
    board["backlog"][0]["activity"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"backlog","author":"One","at":3000,"value":"To do"}));

    call(
        &mut store,
        json!({"op":"save","folder":"Проект","name":"Tasks.todo.json","content":board.to_string()}),
    )?;
    assert_eq!(call(&mut store, read)?, board.to_string());
    Ok(())
}

#[test]
fn legacy_diagram_can_be_opened_and_saved_as_v2() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    let id = login(&mut store, "One");
    populate(&mut store);
    let path = store.directory.join(id).join("Проект/Map.inote.json");
    let read = json!({"op":"read","folder":"Проект","name":"Map.inote.json"});
    let empty: Value = serde_json::from_str(&fs::read_to_string(&path)?)?;
    assert_eq!(empty["version"], 2);

    let mut graph = json!({
        "version":1,
        "nodes":[{"id":"a","kind":"service","label":"API","x":4,"y":6},{"id":"b","kind":"database","label":"DB","x":90,"y":64}],
        "edges":[{"id":"e","source":"a","target":"b"}],
        "viewport":{"x":7,"y":-10,"zoom":0.8}
    });
    fs::write(&path, graph.to_string())?;
    assert_eq!(call(&mut store, read.clone())?, graph.to_string());

    graph["version"] = json!(2);
    graph["edges"][0]["label"] = json!("SQL");
    graph["edges"][0]["dashed"] = json!(false);
    graph["edges"][0]["bidirectional"] = json!(false);
    call(
        &mut store,
        json!({"op":"save","folder":"Проект","name":"Map.inote.json","content":graph.to_string()}),
    )?;
    assert_eq!(call(&mut store, read)?, graph.to_string());
    Ok(())
}

#[test]
fn diagram_text_style_is_optional_and_validated() -> Result<()> {
    let mut graph = example_diagram();
    let style = graph["nodes"][2]
        .as_object_mut()
        .unwrap()
        .remove("textStyle")
        .unwrap();

    files::validate_content("Map.inote.json", &graph.to_string())?;
    graph["nodes"][0]["textStyle"] = style;
    assert!(files::validate_content("Map.inote.json", &graph.to_string()).is_err());

    let mut graph = example_diagram();
    graph["nodes"][2]["textStyle"]
        .as_object_mut()
        .unwrap()
        .remove("color");
    files::validate_content("Map.inote.json", &graph.to_string())?;

    for (field, value) in [
        ("font", json!("unknown")),
        ("size", json!(24)),
        ("align", json!("justify")),
        ("color", json!("#12ef")),
        ("color", json!("#abcdef00")),
        ("color", json!("#12345g")),
        ("color", Value::Null),
    ] {
        let mut graph = example_diagram();
        graph["nodes"][2]["textStyle"][field] = value;
        assert!(
            files::validate_content("Map.inote.json", &graph.to_string()).is_err(),
            "{field}"
        );
    }

    Ok(())
}

#[test]
fn diagram_rejects_invalid_membership_and_edges() {
    for (pointer, value) in [
        ("/nodes/0/groupId", json!("missing")),
        ("/nodes/0/groupId", json!("b")),
        ("/nodes/1/id", json!("a")),
        ("/edges/0/target", json!("missing")),
        ("/edges/0/target", json!("t")),
        ("/edges/0/source", json!("g")),
        ("/edges/0/dashed", json!("true")),
        ("/edges/0/bidirectional", Value::Null),
        ("/version", json!(3)),
    ] {
        let mut graph = example_diagram();
        *graph.pointer_mut(pointer).unwrap() = value;
        assert!(
            files::validate_content("Map.inote.json", &graph.to_string()).is_err(),
            "{pointer}"
        );
    }

    let mut nested = example_diagram();
    nested["nodes"][3]["groupId"] = json!("g");
    assert!(files::validate_content("Map.inote.json", &nested.to_string()).is_err());
}

#[test]
fn interrupted_directory_swap_recovers() -> Result<()> {
    let temp = tempdir()?;
    let path = temp.path().join("app");
    let mut store = Store::open(path.clone())?;
    let id = login(&mut store, "One");
    populate(&mut store);
    let root = store.directory.join(id);
    fs::rename(&root, files::backup(&root))?;
    drop(store);

    Store::open(path)?;
    assert!(root.join("Проект/A.md").exists());
    Ok(())
}
