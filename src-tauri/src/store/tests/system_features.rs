use super::*;

#[test]
fn snapshot_then_restore_does_not_replace_a_live_document() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().into())?;
    let p = login(&mut store, "a");
    call(&mut store, json!({"op":"createFolder","name":"Root"}))?;
    call(
        &mut store,
        json!({"op":"createDocument","folder":"Root","name":"Work.todo.json"}),
    )?;
    let (snap, _) = store.export_profile(&p, 5)?;
    call(
        &mut store,
        json!({"op":"deleteDocument","folder":"Root","name":"Work.todo.json"}),
    )?;
    let guard = store.transfer_state(Some(&p), &p, 5)?.revision;
    store.import_profile(Some(&p), snap, None, guard, 5, "old")?;
    let id = store.trash()?[0]["id"].clone();
    assert_eq!(
        call(
            &mut store,
            json!({"op":"restoreTrash","id":id,"rename":true})
        )?,
        "Root/Work (1).todo.json"
    );
    assert_ne!(
        store.read_draft("Root", "Work.todo.json")?["uid"],
        store.read_draft("Root", "Work (1).todo.json")?["uid"]
    );
    Ok(())
}

#[test]
fn rollback_interrupted_rename_then_expire_and_restore_nested_items() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().into())?;
    let p = login(&mut store, "a");
    call(&mut store, json!({"op":"createFolder","name":"Root"}))?;
    call(
        &mut store,
        json!({"op":"createFolder","parent":"Root","name":"Sub"}),
    )?;
    call(
        &mut store,
        json!({"op":"createDocument","folder":"Root/Sub","name":"Test.todo.json"}),
    )?;
    let root = store.directory.join(&p);
    let stage = files::stage(&root)?.keep();
    let path = stage.file_name().unwrap().to_str().unwrap();
    let moves = json!([[format!("profiles/{p}/Root"), format!("profiles/{path}/old")]]);
    store.db.execute(
        "INSERT INTO file_operation VALUES(1,?,?,0)",
        params![path, moves.to_string()],
    )?;
    fs::rename(root.join("Root"), stage.join("old"))?;
    drop(store);
    let mut store = Store::open(temp.path().into())?;
    login(&mut store, "a");
    assert!(root.join("Root/Sub/Test.todo.json").is_file());
    call(
        &mut store,
        json!({"op":"deleteDocument","folder":"Root/Sub","name":"Test.todo.json"}),
    )?;
    let id = store.trash()?[0]["id"].clone();
    call(&mut store, json!({"op":"deleteFolder","name":"Root"}))?;
    call(
        &mut store,
        json!({"op":"restoreTrash","id":id,"rename":false}),
    )?;
    assert!(root.join("Root/Sub/Test.todo.json").is_file());
    store.db.execute("UPDATE trash SET removed=0", [])?;
    call(&mut store, json!({"op":"expireTrash"}))?;
    assert_eq!(store.trash()?, json!([]));
    assert!(root.join("Root/Sub/Test.todo.json").is_file());
    Ok(())
}

#[test]
fn board_hits_obey_filters_versions_and_inbox_rollback() -> Result<()> {
    let temp = tempdir()?;
    let mut s = Store::open(temp.path().into())?;
    login(&mut s, "one");
    call(&mut s, json!({"op":"createFolder","name":"Work"}))?;
    call(
        &mut s,
        json!({"op":"createDocument","folder":"Work","name":"Jobs.todo.json"}),
    )?;
    let old = s.read_draft("Work", "Jobs.todo.json")?;
    let mut board: Value = serde_json::from_str(old["content"].as_str().unwrap())?;
    board["backlog"] = json!([{"number":1,"title":"Tickets","description":"Возврат билетов","kind":"task","priority":"normal","activity":[],"tags":[]}]);
    board["nextNumber"] = json!(2);
    let id = Uuid::new_v4().to_string();
    call(&mut s, json!({"op":"capture","id":id,"text":"Tickets"}))?;
    let mut req = json!({"op":"convertNote","id":id,"folder":"Work","name":"Jobs.todo.json","version":"stale","content":board.to_string()});
    assert!(call(&mut s, req.clone()).is_err());
    assert_eq!(s.inbox()?[0]["id"], id);
    req["version"] = old["version"].clone();
    call(&mut s, req)?;
    assert_eq!(search(&mut s, "билетов")?[0]["card"], 1);
    let filtered =
        json!({"op":"search","query":"билетов","folder":"Work","extension":".md","source":"task"});
    assert_eq!(call(&mut s, filtered)?, json!([]));
    call(
        &mut s,
        json!({"op":"renameFolder","name":"Work","to":"Next"}),
    )?;
    assert_eq!(search(&mut s, "билетов")?[0]["path"], "Next/Jobs.todo.json");
    Ok(())
}

fn search(s: &mut Store, q: &str) -> Result<Value> {
    while call(s, json!({"op":"indexBatch"}))? == true {}
    call(
        s,
        json!({"op":"search","query":q,"source":"","folder":"","extension":""}),
    )
}

#[test]
fn private_search_tracks_edits_preferences_and_profile_switches() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().into())?;
    login(&mut store, "one");

    let contact = json!({"op":"saveRecord","kind":"contacts",
        "row":{"id":"ren","name":"Рената","notes":"Встреча в понедельник"}});
    let diary = json!({"op":"saveRecord","kind":"diary_entries",
        "row":{"id":"2026-04-06","body":"Встреча с Ренатой","mood":1}});
    call(&mut store, contact.clone())?;
    call(&mut store, diary)?;
    let hits = search(&mut store, "ВСТРЕЧА")?;
    assert_eq!(hits.as_array().unwrap().len(), 2);
    assert!(hits
        .as_array()
        .unwrap()
        .iter()
        .any(|h| h["date"] == "2026-04-06"));

    let prefs = |contacts, diary| {
        json!({"op":"saveLocal","key":"preferences",
        "data":{"days":30,"contacts":contacts,"diary":diary,"calendar":true}})
    };
    call(&mut store, prefs(false, true))?;
    assert_eq!(search(&mut store, "встреча")?[0]["source"], "diary");
    assert_eq!(search(&mut store, "понедельник")?, json!([]));

    let mut edited = contact;
    edited["row"]["notes"] = json!("Уже во вторник");
    call(&mut store, edited)?;
    assert_eq!(search(&mut store, "вторник")?, json!([]));
    call(&mut store, prefs(true, false))?;
    assert_eq!(search(&mut store, "вторник")?[0]["uid"], "ren");
    assert_eq!(search(&mut store, "встреча")?, json!([]));

    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "two");
    assert_eq!(search(&mut store, "вторник")?, json!([]));
    assert_eq!(search(&mut store, "ре")?, json!([]));
    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "one");
    assert_eq!(search(&mut store, "встреча")?, json!([]));
    assert_eq!(search(&mut store, "ре")?[0]["source"], "contacts");
    Ok(())
}

#[test]
fn restores_documents_by_uid_without_restoring_folder_grants() -> Result<()> {
    let temp = tempdir()?;
    let mut s = Store::open(temp.path().into())?;
    login(&mut s, "one");
    call(&mut s, json!({"op":"createFolder","name":"Работа"}))?;
    let uid = call(
        &mut s,
        json!({"op":"copyDraft","folder":"Работа","name":"A.md","content":"Возврат билетов"}),
    )?;
    let first = call(&mut s, json!({"op":"list"}))?[0]["uid"].clone();
    assert_eq!(search(&mut s, "возврат билетов")?[0]["uid"], uid);
    call(&mut s, json!({"op":"deleteFolder","name":"Работа"}))?;
    assert_eq!(search(&mut s, "билетов")?, json!([]));
    let entry = call(&mut s, json!({"op":"trash"}))?[0].clone();
    assert!(entry["size"].as_u64().unwrap() > 0);
    call(&mut s, json!({"op":"createFolder","name":"Работа"}))?;
    let mut restore = json!({"op":"restoreTrash","id":entry["id"],"rename":false});
    assert!(call(&mut s, restore.clone()).is_err());
    restore["rename"] = json!(true);
    assert_eq!(call(&mut s, restore)?, "Работа (1)");
    assert_ne!(
        first,
        search(&mut s, "Работа (1)")?
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["source"] == "folder")
            .unwrap()["uid"]
    );
    assert_eq!(search(&mut s, "би")?[0]["uid"], uid);
    call(
        &mut s,
        json!({"op":"deleteDocument","folder":"Работа (1)","name":"A.md"}),
    )?;
    call(&mut s, json!({"op":"logout"}))?;
    login(&mut s, "two");
    assert_eq!(s.trash()?, json!([]));
    call(&mut s, json!({"op":"logout"}))?;
    login(&mut s, "one");
    call(&mut s, json!({"op":"clear"}))?;
    assert_eq!(s.trash()?, json!([]));
    Ok(())
}

#[test]
fn transfer_inbox_and_consume_once() -> Result<()> {
    let temp = tempdir()?;
    let mut s = Store::open(temp.path().into())?;
    let profile = login(&mut s, "me");
    let id = Uuid::new_v4().to_string();
    call(&mut s, json!({"op":"capture","id":id,"text":"Планы"}))?;
    let (snap, state) = s.export_profile(&profile, 5)?;
    let mut old = serde_json::to_value(&snap)?;
    old["format"] = json!(1);
    old.as_object_mut().unwrap().remove("inbox");
    s.import_profile(
        Some(&profile),
        serde_json::from_value(old)?,
        None,
        state.revision,
        5,
        "old",
    )?;
    assert_eq!(s.inbox()?[0]["text"], "Планы");
    assert!(
        s.transfer_state(Some(&profile), &profile, 5)?
            .possibly_changed
    );
    let convert =
        json!({"op":"convertNote","id":id,"folder":"Ideas","name":"Note.md","content":"Планы"});
    assert!(call(&mut s, convert.clone()).is_err());
    assert_eq!(s.inbox()?[0]["id"], id);
    call(&mut s, json!({"op":"createFolder","name":"Ideas"}))?;
    call(&mut s, convert)?;
    assert_eq!(s.inbox()?, json!([]));
    let event = json!({"op":"convertEvent","id":id,"event":test_event()});
    assert!(call(&mut s, event.clone()).is_err());
    let guard = s.transfer_state(Some(&profile), &profile, 5)?.revision;
    s.import_profile(Some(&profile), snap, None, guard, 5, "new")?;
    call(&mut s, event.clone())?;
    assert!(call(&mut s, event).is_err());
    assert_eq!(search(&mut s, "событие")?[0]["source"], "calendar");
    call(
        &mut s,
        json!({"op":"saveLocal","key":"preferences","data":{"days":30,"contacts":true,"diary":true,"calendar":false}}),
    )?;
    assert_eq!(search(&mut s, "событие")?, json!([]));
    Ok(())
}
