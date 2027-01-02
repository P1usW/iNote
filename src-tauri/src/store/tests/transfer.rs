use super::super::transfer::ProfileData;
use super::*;

fn copy(data: &Value) -> Result<ProfileData> {
    Ok(serde_json::from_value(data.clone())?)
}

#[test]
fn v3_layout_and_local_studio_files_survive_import() -> Result<()> {
    let dir = tempdir()?;
    let mut store = Store::open(dir.path().to_owned())?;
    let profile = login(&mut store, "A");
    let id = Uuid::new_v4().to_string();
    let row = json!({"id":id,"name":"private source"});
    let (baseline, state) = store.export_profile(&profile, 1)?;
    store.save_media(&profile, "screen", &row, true, Some(b"pixels"))?;
    let path = store.media_root(&profile, &id, "screen")?;
    assert_eq!(store.media_list(&profile, "screen")?, json!([row]));
    assert!(store.media_root(&profile, "../bad", "screen").is_err());
    assert!(store.media_list("other", "screen").is_err());
    assert_eq!(
        serde_json::to_value(store.export_profile(&profile, 1)?.0)?,
        serde_json::to_value(&baseline)?
    );
    let mut old = serde_json::to_value(baseline)?;
    old["format"] = json!(3);
    let order = old["order"].as_array_mut().unwrap();
    order.truncate(25);
    order.reverse();
    for key in ["tournaments", "widget_preferences"] {
        old["records"].as_object_mut().unwrap().remove(key);
    }
    store.import_profile(
        Some(&profile),
        copy(&old)?,
        None,
        state.revision,
        1,
        "legacy",
    )?;
    let layout = store.tool_layout()?.0;
    assert_eq!(json!(&layout[..25]), old["order"]);
    assert_eq!(layout[25..], personal::TOOLS[25..]);
    store.clear_files()?;
    assert_eq!(fs::read(path.join("image.png"))?, b"pixels");
    store.delete_media(&profile, &id, "screen")?;
    assert!(!path.exists());
    let asset = Uuid::new_v4().to_string();
    let mut project = json!({"id":id,"assets":[{"asset":asset}],"clips":[]});
    store.save_media(&profile, "audio", &project, true, None)?;
    let raw = path.join(format!("{asset}.source"));
    fs::write(&raw, b"recording")?;
    assert!(store.discard_recording(&profile, &id, &asset).is_err());
    assert!(raw.exists());
    project["assets"] = json!([]);
    store.save_media(&profile, "audio", &project, false, None)?;
    store.discard_recording(&profile, &id, &asset)?;
    assert!(!raw.exists());
    store.remove_tree(&profile, true)?;
    assert!(!path.exists());
    Ok(())
}

#[test]
fn v2_snapshot_keeps_original_balance_and_dated_transactions() -> Result<()> {
    let temp = tempdir()?;
    let mut source = Store::open(temp.path().join("source"))?;
    let id = login(&mut source, "A");
    let settings = json!({"id":"settings","opening":3200,"currency":"EUR"});
    let tx = json!({"id":"old","category":"food","cents":-800,"date":"2026-03-01"});
    source.save_record("finance_settings", settings.clone())?;
    source.save_record("finance_transactions", tx.clone())?;
    let mut old = serde_json::to_value(source.export_profile(&id, 9)?.0)?;
    old["format"] = json!(2);
    for kind in [
        "finance_accounts",
        "finance_budgets",
        "finance_schedules",
        "diary_photos",
        "diary_preferences",
        "tracking_preferences",
        "calendar_rules",
    ] {
        old["records"].as_object_mut().unwrap().remove(kind);
    }

    let mut target = Store::open(temp.path().join("target"))?;
    target.import_profile(None, copy(&old)?, None, None, 9, "a1")?;
    assert_eq!(login(&mut target, "A"), id);
    assert_eq!(target.list_records("finance_settings")?, json!([settings]));
    assert_eq!(target.list_records("finance_transactions")?, json!([tx]));
    assert_eq!(target.list_records("finance_accounts")?, json!([]));
    Ok(())
}

#[test]
fn round_trip_across_devices_preserves_identity_and_dependencies() -> Result<()> {
    let temp = tempdir()?;
    let mut source = Store::open(temp.path().join("a"))?;
    let id = login(&mut source, "Иван");
    populate(&mut source);
    call(
        &mut source,
        json!({"op":"createFolder","parent":"Empty","name":"Nested"}),
    )?;
    for name in [
        "File.mmd",
        "File.table.json",
        "File.erd.json",
        "File.canvas.json",
        "File.gantt.json",
        "File.mind.json",
        "File.slides.json",
        "File.notebook.json",
    ] {
        call(
            &mut source,
            json!({"op":"createDocument","folder":"Проект","name":name}),
        )?;
    }
    call(
        &mut source,
        json!({"op":"copyDraft","folder":"Проект","name":"Book.pdf.json","content":sample_pdf().to_string()}),
    )?;
    let uid: String = source.db.query_row(
        "SELECT uid FROM items WHERE profile=? AND name='A.md'",
        [&id],
        |r| r.get(0),
    )?;
    let canvas = json!({"version":1,"objects":[{"id":"a","kind":"file","link":uid,
        "x":1,"y":1,"width":200,"height":120,"size":12,"stroke":"#222222","fill":"#ffffff",
        "text":"","group":"","angle":0,"src":"","bold":false}]});
    call(
        &mut source,
        json!({"op":"save","folder":"Проект","name":"File.canvas.json","content":canvas.to_string()}),
    )?;
    call(
        &mut source,
        json!({"op":"setFolderPinned","folder":"Проект","pinned":true}),
    )?;
    call(
        &mut source,
        json!({"op":"setFolderPreferences","folder":"Проект","preferences":{"sort":"name","view":"list"}}),
    )?;
    call(
        &mut source,
        json!({"op":"setToolFavorite","tool":"diary","favorite":true}),
    )?;
    call(
        &mut source,
        json!({"op":"setAvatar","avatar":avatar_data()?}),
    )?;
    let mut event = test_event();
    event["reminders"] = json!([{"id":Uuid::new_v4().to_string(),"at":"2024-02-29T12:30","minutes":0,"until":12345}]);
    event["occurrences"] = json!(2);
    event["repeatDays"] = json!(7);
    call(
        &mut source,
        json!({"op":"createCalendarEvent","event":event}),
    )?;
    for (kind, row) in [
        (
            "timer_preferences",
            json!({"id":"prefs","volume":0.5,"sound":true,"showTimer":false,"showWatch":true,"desktopTimer":false}),
        ),
        (
            "today_preferences",
            json!({"id":"prefs","auto":false,"enabled":["calendar"],"order":[
                "calendar","timeTracking","timer","recent","diary","finance","library","cards","typing"
            ]}),
        ),
        (
            "library_items",
            json!({"id":"book","kind":"book","name":"Book","status":"current","rating":5,"progress":6,"total":138,"season":0}),
        ),
        (
            "typing_texts",
            json!({"id":"text","name":"Title","body":"hello","lang":"en"}),
        ),
        (
            "typing_preferences",
            json!({"id":"prefs","lang":"en","mode":"custom","keys":true,"textEn":"text","count":25,"length":60}),
        ),
        (
            "typing_results",
            json!({"id":"res","at":1200,"speed":15,"accuracy":99,"seconds":35,"errors":{},"lang":"en"}),
        ),
        (
            "contacts",
            json!({"id":"c","name":"Аня","birthday":"1990-02-01"}),
        ),
        ("finance_categories", json!({"id":"food","name":"Food"})),
        ("http_collections", json!({"id":"api","name":"API"})),
        (
            "http_requests",
            json!({"id":"get","parent":"api","name":"list","url":"{{baseUrl}}","params":[],"fields":[],"headers":[]}),
        ),
        (
            "time_projects",
            json!({"id":"p","name":"Project","color":"#6699ff","archived":false}),
        ),
        (
            "time_entries",
            json!({"id":"t","parent":"p","start":1000,"end":null,"notes":"running"}),
        ),
        (
            "diary_entries",
            json!({"id":"2026-01-03","body":"diary","mood":1}),
        ),
        (
            "language_decks",
            json!({"id":"deck","name":"Russian","from":"ru","to":"en"}),
        ),
        (
            "language_cards",
            json!({"id":"card","parent":"deck","front":"привет","back":"hello"}),
        ),
        (
            "finance_settings",
            json!({"id":"settings","opening":10,"currency":"EUR"}),
        ),
        (
            "finance_transactions",
            json!({"id":"tx","category":"food","cents":-21,"date":"2026-12-01"}),
        ),
        ("http_environments", json!({"id":"dev","name":"env"})),
        (
            "world_clocks",
            json!({"id":"prefs","base":"Asia/Tokyo","cities":[{"zone":"Asia/Tokyo","today":true,"from":540,"to":1080}]}),
        ),
        (
            "recorder_preferences",
            json!({"id":"prefs","compact":false,"desktop":true}),
        ),
        (
            "recordings",
            json!({"id":"voice","name":"Voice","at":1200,"duration":600,"mime":"audio/webm","data":"YQ=="}),
        ),
        (
            "http_variables",
            json!({"id":"token","parent":"dev","name":"token","secret":true,"value":""}),
        ),
    ] {
        call(
            &mut source,
            json!({"op":"saveRecord","kind":kind,"row":row}),
        )?;
    }
    source
        .db
        .execute("UPDATE mcp_state SET enabled=1 WHERE profile=?", [&id])?;
    let note = Uuid::new_v4().to_string();
    call(
        &mut source,
        json!({"op":"capture","id":note,"text":"Разобрать материалы"}),
    )?;
    call(
        &mut source,
        json!({"op":"saveLocal","key":"preferences","data":{"days":7,"contacts":false,"diary":true,"calendar":true}}),
    )?;
    source.save_record("finance_accounts",json!({"id":"cash","name":"Cash","type":"cash","opening":550,"archived":false,"color":"#334455"}))?;
    source.save_record(
        "finance_budgets",
        json!({"id":"food-2026-03","category":"food","month":"2026-03","limit":200}),
    )?;
    source.save_record("finance_schedules",json!({"id":"salary","category":"other","date":"2026-03-01","account":"cash","cents":15000,"interval":"month","notes":"pay"}))?;
    source.save_record("diary_photos",json!({"id":"photo","parent":"2026-01-03","data":"data:image/png;base64,iVBORw0KGgo=","thumb":"data:image/jpeg;base64,/9j/"}))?;
    source.save_record("diary_preferences", json!({"id":"prefs","memories":true}))?;
    source.save_record("tournaments",json!({"id":"test","name":"Cup","format":"cup","teams":[],"scores":{},"ties":["difference","scored","direct","seed"],"groups":2,"qualify":1,"extra":0,"win":3,"draw":1,"loss":0}))?;
    source.save_record("widget_preferences",json!({"id":"quick","desktop":true,"inside":false,"top":true,"compact":false,"locked":false,"always":true,"opacity":90,"width":300,"fg":"","bg":"","zones":[]}))?;
    source.save_record(
        "tracking_preferences",
        json!({"id":"prefs","desktop":true,"inside":true}),
    )?;
    let mut repeat = test_event();
    repeat["recurrence"] = json!({"frequency":"week","interval":2,"weekdays":[1,5]});
    call(
        &mut source,
        json!({"op":"createCalendarEvent","event":repeat}),
    )?;
    let (data, local) = source.export_profile(&id, 9)?;
    assert!(local.tracking);
    let json = serde_json::to_value(&data)?;
    assert_eq!(json["format"], 4);
    assert_eq!(json["inbox"][0]["id"], note);
    assert_eq!(
        json["records"].as_object().unwrap().len(),
        records::TABLES.len()
    );
    assert_eq!(json["items"].as_array().unwrap().len(), 15);
    for &(kind, _) in records::TABLES {
        assert!(json["records"][kind][0]["id"].is_string(), "{kind}");
    }
    assert!(json["records"]["time_entries"][0]["end"].as_i64().unwrap() > 1000);
    assert!(source.list_records("active_time")?[0]["end"].is_null());
    assert!(!json.to_string().contains("mcp_state"));
    let blocked = source.import_profile(Some(&id), copy(&json)?, None, local.revision, 9, "a1");
    assert_eq!(blocked.unwrap_err().to_string(), "tracking");
    assert!(source.list_records("active_time")?[0]["end"].is_null());

    let mut target = Store::open(temp.path().join("b"))?;
    let other = login(&mut target, "Other");
    populate(&mut target);
    let before = serde_json::to_value(target.export_profile(&other, 9)?.0)?;
    call(&mut target, json!({"op":"logout"}))?;
    target.import_profile(None, data, None, None, 9, "a1")?;
    assert_eq!(login(&mut target, "Иван"), id);
    assert_eq!(target.inbox()?, json["inbox"]);
    assert_eq!(
        target.read_draft("Проект", "Book.pdf.json")?["content"],
        sample_pdf().to_string()
    );
    assert!(target.local_state_value("preferences")?.is_null());
    let restored_uid: String = target.db.query_row(
        "SELECT uid FROM items WHERE profile=? AND name='A.md'",
        [&id],
        |r| r.get(0),
    )?;
    let canvas: Value = serde_json::from_slice(&fs::read(
        target.directory.join(&id).join("Проект/File.canvas.json"),
    )?)?;
    assert_eq!(canvas["objects"][0]["link"], restored_uid);
    let (restored, local) = target.export_profile(&id, 9)?;
    assert_eq!(serde_json::to_value(restored)?, json);
    assert!(!local.tracking && !local.possibly_changed);
    assert_eq!(local.base.as_deref(), Some("a1"));
    assert!(target.export_profile(&other, 9).is_err());
    let root = target.directory.join(&id);
    fs::write(root.join("Проект/unmanaged.bin"), b"keep")?;
    fs::write(root.join("Проект/.private"), b"keep")?;
    call(
        &mut target,
        json!({"op":"save","folder":"Проект","name":"A.md","content":"new"}),
    )?;
    assert!(target
        .import_profile(Some(&id), copy(&json)?, None, local.revision, 9, "b")
        .is_err());
    let dirty = target.transfer_state(Some(&id), &id, 9)?;
    assert!(dirty.possibly_changed);
    target
        .db
        .execute("UPDATE mcp_state SET enabled=1 WHERE profile=?", [&id])?;
    target.import_profile(Some(&id), copy(&json)?, None, dirty.revision, 9, "b")?;
    let enabled: bool = target.db.query_row(
        "SELECT enabled FROM mcp_state WHERE profile=?",
        [&id],
        |r| r.get(0),
    )?;
    assert!(!enabled);
    assert_eq!(fs::read(root.join("Проект/unmanaged.bin"))?, b"keep");
    assert_eq!(fs::read(root.join("Проект/.private"))?, b"keep");
    assert_eq!(fs::read_to_string(root.join("Проект/A.md"))?, "# Ёж\r\n");
    assert!(!fs::read_dir(&target.directory)?
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with('.')));
    call(&mut target, json!({"op":"logout"}))?;
    login(&mut target, "Other");
    assert_eq!(
        serde_json::to_value(target.export_profile(&other, 9)?.0)?,
        before
    );
    Ok(())
}

#[test]
fn malformed_or_stale_import_never_replaces_files_or_records() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("one"))?;
    let id = login(&mut store, "A");
    populate(&mut store);
    let (data, local) = store.export_profile(&id, 1)?;
    let baseline = serde_json::to_value(data)?;
    let mut invalid = baseline.clone();
    invalid["inbox"] = Value::Null;
    assert!(store
        .import_profile(Some(&id), copy(&invalid)?, None, local.revision, 1, "b")
        .is_err());
    invalid = baseline.clone();
    invalid["records"]["world_clocks"] = json!([{"id":"prefs","base":"UTC","cities":[{"zone":"UTC","from":0,"to":1441,"today":false}]}]);
    assert!(store
        .import_profile(Some(&id), copy(&invalid)?, None, local.revision, 1, "b")
        .is_err());
    invalid = baseline.clone();
    invalid["items"][0]["path"] = json!("../out");
    assert!(store
        .import_profile(Some(&id), copy(&invalid)?, None, local.revision, 1, "b")
        .is_err());
    invalid = baseline.clone();
    invalid["records"]["http_variables"] =
        json!([{"id":"x","parent":"missing","name":"bad","secret":true,"value":"forbidden"}]);
    assert!(store
        .import_profile(Some(&id), copy(&invalid)?, None, local.revision, 1, "b")
        .is_err());
    assert_eq!(
        serde_json::to_value(store.export_profile(&id, 1)?.0)?,
        baseline
    );
    assert!(!store.directory.join("out").exists());
    assert!(store.transfer_state(Some(&id), &id, 1)?.base.is_none());
    store.bump(&id, true)?;
    assert!(store
        .import_profile(Some(&id), copy(&baseline)?, None, local.revision, 1, "x")
        .is_err());
    call(&mut store, json!({"op":"logout"}))?;
    assert!(store
        .import_profile(Some(&id), copy(&baseline)?, None, local.revision, 1, "x")
        .is_err());

    let mut new = Store::open(temp.path().join("two"))?;
    let other = login(&mut new, "a");
    assert!(new
        .import_profile(Some(&other), copy(&baseline)?, None, None, 1, "x")
        .is_err());
    new.import_profile(Some(&other), copy(&baseline)?, Some("copy"), None, 1, "x")?;
    assert_eq!(new.active_profile()?, other);
    Ok(())
}

#[test]
fn import_prior_tool_layout_and_events_without_reminders() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("old"))?;
    let id = login(&mut store, "A");
    call(
        &mut store,
        json!({"op":"createCalendarEvent","event":test_event()}),
    )?;
    let (data, local) = store.export_profile(&id, 1)?;
    let mut snapshot = serde_json::to_value(data)?;
    snapshot["format"] = json!(3);
    let order = snapshot["order"].as_array_mut().unwrap();
    order.truncate(20);
    order.reverse();
    for name in [
        "world_clocks",
        "recordings",
        "recorder_preferences",
        "widget_preferences",
        "tournaments",
    ] {
        snapshot["records"].as_object_mut().unwrap().remove(name);
    }
    let event = snapshot["events"][0].as_object_mut().unwrap();
    event.remove("reminders");
    event.remove("series");
    store.import_profile(Some(&id), copy(&snapshot)?, None, local.revision, 1, "b")?;
    let layout = store.tool_layout()?.0;
    assert_eq!(json!(&layout[..20]), snapshot["order"]);
    assert_eq!(layout[20..], personal::TOOLS[20..]);
    assert_eq!(store.reminder_events()?, json!([]));
    assert_eq!(store.recordings(None)?, json!([]));
    Ok(())
}

#[test]
fn full_database_rolls_back_import_and_allows_retry() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().to_owned())?;
    let id = login(&mut store, "A");
    populate(&mut store);
    let (data, local) = store.export_profile(&id, 1)?;
    let baseline = serde_json::to_value(data)?;
    let mut large = baseline.clone();
    large["records"]["diary_entries"] = json!([{
        "id":"2026-03-05", "mood":1, "body":"a".repeat(512 * 1024)
    }]);

    // Restrict only this temporary SQLite database. No real disk is filled.
    let pages: u32 = store
        .db
        .query_row("PRAGMA page_count", [], |row| row.get(0))?;
    store
        .db
        .execute_batch(&format!("PRAGMA max_page_count={pages}"))?;
    let outcome = store.import_profile(Some(&id), copy(&large)?, None, local.revision, 1, "new");
    let error = outcome.unwrap_err().downcast::<rusqlite::Error>()?;
    assert_eq!(
        error.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DiskFull)
    );
    drop(store);

    let mut store = Store::open(temp.path().to_owned())?;
    assert_eq!(login(&mut store, "A"), id);
    let (data, state) = store.export_profile(&id, 1)?;
    assert_eq!(serde_json::to_value(data)?, baseline);
    assert!(state.base.is_none());
    store.import_profile(Some(&id), copy(&large)?, None, state.revision, 1, "new")?;
    assert_eq!(
        serde_json::to_value(store.export_profile(&id, 1)?.0)?,
        large
    );
    Ok(())
}

#[test]
fn interrupted_publication_follows_sqlite_commit_on_restart() -> Result<()> {
    for committed in [false, true] {
        let temp = tempdir()?;
        let mut store = Store::open(temp.path().to_owned())?;
        let id = login(&mut store, "A");
        let root = store.directory.join(&id);
        let stage = files::stage(&root)?.keep();
        let name = stage.file_name().unwrap().to_string_lossy();
        store.db.execute(
            "INSERT INTO sync_import VALUES(1,?,?,1,?)",
            params![id, name, committed],
        )?;
        fs::write(root.join("note"), "old")?;
        fs::rename(&root, stage.join("old"))?;
        fs::create_dir(&root)?;
        fs::write(root.join("note"), "new")?;
        drop(store);
        let _reopened = Store::open(temp.path().to_owned())?;
        assert_eq!(
            fs::read_to_string(root.join("note"))?,
            if committed { "new" } else { "old" }
        );
        assert!(!stage.exists());
    }
    Ok(())
}
