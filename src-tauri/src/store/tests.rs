use super::*;
use std::io::Write;
use tempfile::tempdir;
use zip::{write::SimpleFileOptions, ZipWriter};

mod system_features;
mod transfer;

fn sample_pdf() -> Value {
    use base64::prelude::*;
    json!({"version":1,"data":BASE64_STANDARD.encode(b"%PDF-1.7\n%%EOF"),"lastPage":2,
        "pages":[{"width":600,"height":800,"text":"First paragraph"},{"width":800,"height":600,"text":"Нагрузка"}],
        "bookmarks":[{"page":2,"name":"Схема","id":"a"}],
        "marks":[{"id":"b","page":2,"text":"","comment":"Проверить давление","color":"#fef123",
            "rects":[{"x":0.1,"y":0.2,"width":0.7,"height":0.3}]}]})
}

#[test]
fn pdf_and_notebook_search_and_archive() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    let p = login(&mut store, "one");
    call(&mut store, json!({"op":"createFolder","name":"Root"}))?;
    let name = "Manual.pdf.json";
    assert!(call(
        &mut store,
        json!({"op":"createDocument","folder":"Root","name":name})
    )
    .is_err());
    let content = sample_pdf().to_string();
    let import = json!({"op":"copyDraft","folder":"Root","name":name,"content":content});
    call(&mut store, import.clone())?;
    assert!(call(&mut store, import).is_err());
    let sheet = json!({"version":1,"blocks":[
        {"id":"a","kind":"formula","formula":"Длина := 6 м","unit":""},
        {"id":"b","kind":"table","name":"A","rows":[["12345","6"]]}]});
    call(
        &mut store,
        json!({"op":"copyDraft","folder":"Root","name":"Work.notebook.json","content":sheet.to_string()}),
    )?;
    store.index_batch()?;
    for (q, page) in [("нагрузка", 2), ("давление", 2), ("схема", 2), ("First", 1)]
    {
        let hits = store.search(q, "document", "Root", files::PDF)?;
        assert_eq!(hits[0]["page"], page);
        assert_eq!(hits[0]["title"], name);
        assert_eq!(hits[0]["path"], "Root/Manual.pdf.json");
    }
    assert_eq!(
        store
            .search("Manual", "", "", "")?
            .as_array()
            .unwrap()
            .len(),
        1
    );
    for q in ["Длина", "12345"] {
        assert_eq!(
            store.search(q, "", "", "")?[0]["title"],
            "Work.notebook.json"
        );
    }

    let path = temp.path().join("books.zip");
    store.run(Some(&p), Request::ExportZip, Some(&path))?;
    call(&mut store, json!({"op":"logout"}))?;
    let other = login(&mut store, "two");
    assert_eq!(store.search("нагрузка", "", "", "")?, json!([]));
    for _ in 0..2 {
        store.run(Some(&other), Request::ImportZip, Some(&path))?;
    }
    assert_eq!(
        store.read_draft("Root", "Manual (2).pdf.json")?["content"],
        content
    );
    assert_eq!(
        store.read_draft("Root", "Work (2).notebook.json")?["content"],
        sheet.to_string()
    );

    for (key, value) in [
        ("lastPage", json!(3)),
        ("data", json!("YWJj")),
        ("pages", json!([])),
    ] {
        let mut bad = sample_pdf();
        bad[key] = value;
        assert!(files::validate_content(name, &bad.to_string()).is_err());
    }
    let mut bad = sample_pdf();
    bad["marks"][0]["rects"][0]["x"] = json!(0.9);
    assert!(files::validate_content(name, &bad.to_string()).is_err());
    Ok(())
}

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

fn test_event() -> Value {
    json!({
        "title":" Событие ", "description":"Описание", "color":"#f0abDE",
        "start":"2024-02-29T23:00", "end":"2024-03-01T01:00", "allDay":false
    })
}

fn avatar_data() -> Result<String> {
    use base64::prelude::*;

    let mut buffer = vec![];
    let mut encoder = png::Encoder::new(&mut buffer, 256, 256);
    encoder.set_color(png::ColorType::Grayscale);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&vec![128; 256 * 256])?;
    writer.finish()?;

    Ok(BASE64_STANDARD.encode(buffer))
}

#[test]
fn existing_profiles_gain_empty_personal_data_without_losing_files() -> Result<()> {
    let temp = tempdir()?;
    let path = temp.path().join("app");
    let mut store = Store::open(path.clone())?;
    let id = login(&mut store, "Existing");
    populate(&mut store);

    // Reproduce the previous schema in this temporary database.
    store.db.execute_batch(
        "DROP TABLE language_cards;
         DROP TABLE language_decks;
         DROP TABLE diary_entries;
         DROP TABLE calendar_events;
         DROP TABLE favorite_tools;
         DROP TABLE tool_order;
         DROP TABLE profile_avatars;
         ALTER TABLE items DROP COLUMN preferences;",
    )?;
    drop(store);

    let mut store = Store::open(path)?;
    assert_eq!(login(&mut store, "Existing"), id);
    assert_eq!(store.list_records("diary_entries")?, json!([]));
    assert_eq!(store.list_records("language_cards")?, json!([]));
    let list = call(&mut store, json!({"op":"list"}))?;
    assert_eq!(
        list[0]["preferences"],
        json!({"view":"table","sort":"date"})
    );
    let state = store.snapshot()?;
    assert!(state["profiles"][0]["avatar"].is_null());
    assert_eq!(state["favoriteTools"], json!([]));
    assert_eq!(
        call(
            &mut store,
            json!({"op":"read","folder":"Проект","name":"A.md"})
        )?,
        "# Ёж\r\n"
    );
    assert!(call(
        &mut store,
        json!({"op":"createCalendarEvent","event":test_event()})
    )?
    .is_string());

    Ok(())
}

#[test]
fn personal_data_survives_restart_clear_and_zip_but_follows_its_owner() -> Result<()> {
    let temp = tempdir()?;
    let path = temp.path().join("app");
    let mut store = Store::open(path.clone())?;
    let avatar = avatar_data()?;
    let favorite = json!({"op":"setToolFavorite","tool":"calendar","favorite":true});
    let list =
        json!({"op":"listCalendarEvents","start":"2024-03-01T00:00","end":"2024-03-02T00:00"});
    assert!(call(&mut store, favorite.clone()).is_err());
    let alice = login(&mut store, "Alice");

    call(&mut store, json!({"op":"setAvatar","avatar":avatar}))?;
    call(&mut store, favorite.clone())?;
    call(&mut store, favorite.clone())?;
    let id = call(
        &mut store,
        json!({"op":"createCalendarEvent","event":test_event()}),
    )?;
    populate(&mut store);
    let zip = temp.path().join("docs.zip");
    store.run(Some(&alice), Request::ExportZip, Some(&zip))?;
    call(&mut store, json!({"op":"clear"}))?;
    store.run(Some(&alice), Request::ImportZip, Some(&zip))?;
    drop(store);

    let mut store = Store::open(path)?;
    let snapshot = store.snapshot()?;
    assert_eq!(snapshot["profiles"][0]["avatar"], avatar);
    assert_eq!(snapshot["favoriteTools"], json!([]));
    assert_eq!(login(&mut store, "Alice"), alice);
    assert_eq!(store.snapshot()?["favoriteTools"], json!(["calendar"]));
    let events = call(&mut store, list.clone())?;
    assert_eq!(events.as_array().unwrap().len(), 1);
    assert_eq!(events[0]["id"], id);
    assert_eq!(events[0]["title"], "Событие");

    call(&mut store, json!({"op":"logout"}))?;
    let bob = login(&mut store, "Bob");
    store.run(Some(&bob), Request::ImportZip, Some(&zip))?;
    assert_eq!(call(&mut store, list.clone())?, json!([]));
    assert_eq!(store.snapshot()?["favoriteTools"], json!([]));
    assert!(store.snapshot()?["profiles"][1]["avatar"].is_null());
    assert!(store
        .run(Some(&alice), serde_json::from_value(favorite)?, None)
        .is_err());
    assert!(call(
        &mut store,
        json!({"op":"updateCalendarEvent","id":id,"event":test_event()})
    )
    .is_err());
    assert!(call(&mut store, json!({"op":"deleteCalendarEvent","id":id})).is_err());

    call(&mut store, json!({"op":"logout"}))?;
    call(&mut store, json!({"op":"deleteProfile","id":alice}))?;
    for table in ["calendar_events", "favorite_tools", "profile_avatars"] {
        let count: i64 = store
            .db
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?;
        assert_eq!(count, 0);
    }

    Ok(())
}

#[test]
fn tools_belong_to_profile_and_do_not_leak_into_archives() -> Result<()> {
    let temp = tempdir()?;
    let root = temp.path().join("tools");
    let mut store = Store::open(root.clone())?;
    let alice = login(&mut store, "Alice");
    populate(&mut store);

    for (kind, row) in [
        (
            "diary_entries",
            json!({"id":"2024-02-29","body":"# Test","mood":1}),
        ),
        (
            "contacts",
            json!({"id":"person","name":"Ivan","birthday":"2024-02-29"}),
        ),
        (
            "language_decks",
            json!({"id":"deck","name":"My words","from":"ru","to":"en"}),
        ),
        (
            "language_cards",
            json!({"id":"word","parent":"deck","front":"один","back":"one"}),
        ),
        (
            "finance_transactions",
            json!({"id":"tx","date":"2026-01-05","cents":-21,"category":"food"}),
        ),
        ("http_environments", json!({"id":"dev","name":"dev"})),
        (
            "http_variables",
            json!({"id":"var","parent":"dev","name":"token","value":"","secret":true}),
        ),
        ("http_collections", json!({"id":"api","name":"api"})),
        (
            "http_requests",
            json!({"id":"get","parent":"api","name":"list","url":"{{baseUrl}}","params":[],"fields":[],"headers":[]}),
        ),
    ] {
        call(&mut store, json!({"op":"saveRecord","kind":kind,"row":row}))?;
        assert_eq!(store.list_records(kind)?, json!([row]));
    }

    assert!(store
        .save_record(
            "http_variables",
            json!({"id":"var","name":"token","parent":"dev","secret":true,"value":"secret"})
        )
        .is_err());
    let unsafe_request = json!({
        "id":"get","parent":"api","name":"list",
        "headers":[{"name":"Authorization","value":"secret","secret":false}],
        "params":[],"fields":[]
    });
    assert!(store.save_record("http_requests", unsafe_request).is_err());
    assert!(store
        .save_record(
            "finance_settings",
            json!({
                "id":"settings","currency":"USD","opening":0
            })
        )
        .is_err());
    store.save_record(
        "finance_settings",
        json!({
            "id":"settings","currency":"RUB","opening":100
        }),
    )?;
    assert!(store.delete_record("finance_settings", "settings").is_err());

    assert!(store
        .save_record(
            "diary_entries",
            json!({"id":"2026-02-29","body":"oops","mood":1})
        )
        .is_err());
    assert!(store.list_records("profiles").is_err());
    assert!(store
        .save_record(
            "finance_transactions",
            json!({"id":"tx","date":"2026-01-05","cents":1.1,"category":"salary"})
        )
        .is_err());
    for tool in [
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
    ] {
        call(
            &mut store,
            json!({"op":"setToolFavorite","tool":tool,"favorite":true}),
        )?;
    }

    let zip = temp.path().join("files.zip");
    store.run(Some(&alice), Request::ExportZip, Some(&zip))?;
    call(&mut store, json!({"op":"clear"}))?;
    drop(store);

    let mut store = Store::open(root)?;
    let bob = login(&mut store, "Bob");
    store.run(Some(&bob), Request::ImportZip, Some(&zip))?;
    assert_eq!(store.list_records("diary_entries")?, json!([]));
    assert!(store.delete_record("contacts", "person").is_err());
    assert!(store
        .save_record(
            "language_cards",
            json!({"id":"c","parent":"deck","front":"x","back":"y"})
        )
        .is_err());
    assert!(store
        .run(
            Some(&alice),
            Request::ListRecords {
                kind: "contacts".into()
            },
            None
        )
        .is_err());
    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "Alice");
    assert_eq!(
        store.snapshot()?["favoriteTools"].as_array().unwrap().len(),
        16
    );
    assert_eq!(store.list_records("diary_entries")?[0]["body"], "# Test");
    store.delete_record("language_decks", "deck")?;
    assert_eq!(store.list_records("language_cards")?, json!([]));
    call(&mut store, json!({"op":"logout"}))?;
    call(&mut store, json!({"op":"deleteProfile","id":alice}))?;
    for table in [
        "contacts",
        "finance_transactions",
        "diary_entries",
        "http_variables",
        "http_requests",
    ] {
        assert_eq!(
            store
                .db
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r
                    .get::<_, usize>(0))?,
            0
        );
    }
    Ok(())
}

#[test]
fn personal_data_validation_and_calendar_boundaries() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().to_owned())?;
    let profile = login(&mut store, "Demo");
    assert!(call(&mut store, json!({"op":"setAvatar","avatar":"AA=="})).is_err());
    assert!(call(
        &mut store,
        json!({"op":"setToolFavorite","tool":"invalid","favorite":true})
    )
    .is_err());
    call(
        &mut store,
        json!({"op":"setAvatar","avatar":avatar_data()?}),
    )?;
    call(&mut store, json!({"op":"setAvatar","avatar":null}))?;
    assert!(store.snapshot()?["profiles"][0]["avatar"].is_null());
    call(
        &mut store,
        json!({"op":"setToolFavorite","tool":"calendar","favorite":true}),
    )?;
    call(
        &mut store,
        json!({"op":"setToolFavorite","tool":"calendar","favorite":false}),
    )?;
    assert_eq!(store.snapshot()?["favoriteTools"], json!([]));

    for (field, value) in [
        ("title", json!("  ")),
        ("color", json!("#zzzzzz")),
        ("allDay", json!(true)),
        ("start", json!("2023-02-29T09:00")),
        ("end", json!("2024-02-29T23:00")),
        ("end", json!("2024-02-29T09:00")),
        ("end", json!("2024-03-01T25:30")),
    ] {
        let mut event = test_event();
        event[field] = value;
        assert!(call(
            &mut store,
            json!({"op":"createCalendarEvent","event":event})
        )
        .is_err());
    }

    let id = call(
        &mut store,
        json!({"op":"createCalendarEvent","event":test_event()}),
    )?;
    let mut event = test_event();
    event["allDay"] = json!(true);
    event["start"] = json!("2024-02-29T00:00");
    event["end"] = json!("2024-03-02T00:00");
    call(
        &mut store,
        json!({"op":"updateCalendarEvent","id":id,"event":event}),
    )?;
    let list = |start: &str, end: &str| Request::ListCalendarEvents {
        start: start.into(),
        end: end.into(),
    };
    for range in [
        list("2024-02-28T00:00", "2024-02-29T00:00"),
        list("2024-03-02T00:00", "2024-03-03T00:00"),
    ] {
        assert_eq!(store.run(Some(&profile), range, None)?, json!([]));
    }

    let range = || list("2024-03-01T00:00", "2024-03-02T00:00");
    let events = store.run(Some(&profile), range(), None)?;
    assert_eq!(events[0]["allDay"], true);
    assert_eq!(events[0]["color"], event["color"]);
    call(&mut store, json!({"op":"deleteCalendarEvent","id":id}))?;
    assert_eq!(store.run(Some(&profile), range(), None)?, json!([]));

    Ok(())
}

#[test]
fn voice_catalog_omits_audio_and_isolates_profiles() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    let a = login(&mut store, "A");
    let row =
        json!({"id":"r","name":"Take","duration":5,"at":100,"mime":"audio/ogg","data":"YWJj"});
    call(
        &mut store,
        json!({"op":"compareRecord","kind":"recordings","id":"r","previous":null,"row":row}),
    )?;
    let meta = call(&mut store, json!({"op":"recordings"}))?;
    assert!(meta[0].get("data").is_none());
    assert_eq!(meta[0]["name"], "Take");
    assert_eq!(store.recordings(Some("r".into()))?, row);
    let mut bad = row.clone();
    bad["data"] = json!("!");
    assert!(call(
        &mut store,
        json!({"op":"saveRecord","kind":"recordings","row":bad})
    )
    .is_err());
    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "B");
    assert!(store
        .run(Some(&a), Request::Recordings { id: None }, None)
        .is_err());
    assert!(store.recordings(Some("r".into())).is_err());
    assert_eq!(store.recordings(None)?, json!([]));
    Ok(())
}

#[test]
fn reminders_follow_events_and_survive_reopening() -> Result<()> {
    let temp = tempdir()?;
    let root = temp.path().join("app");
    let mut store = Store::open(root.clone())?;
    login(&mut store, "A");
    let rule = Uuid::new_v4().to_string();
    let mut event = test_event();
    event["occurrences"] = json!(2);
    event["repeatDays"] = json!(7);
    event["reminders"] = json!([{"id":rule,"minutes":30}]);
    let id = call(
        &mut store,
        json!({"op":"createCalendarEvent","event":event}),
    )?;
    let events = store.reminder_events()?;
    assert_eq!(events.as_array().unwrap().len(), 2);
    assert_eq!(events[0]["series"], events[1]["series"]);
    call(
        &mut store,
        json!({"op":"resolveReminder","id":id,"rule":rule,"until":123}),
    )?;
    drop(store);
    let mut store = Store::open(root)?;
    login(&mut store, "B");
    assert_eq!(store.reminder_events()?, json!([]));
    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "A");
    let mut first = store.event_rows("AND id=?2", &[id.as_str().unwrap()])?[0].clone();
    assert_eq!(first["reminders"][0]["until"], 123);
    call(
        &mut store,
        json!({"op":"resolveReminder","id":id,"rule":rule}),
    )?;
    call(
        &mut store,
        json!({"op":"updateCalendarEvent","id":id,"event":first}),
    )?;
    assert_eq!(
        store.event_rows("AND id=?2", &[id.as_str().unwrap()])?[0]["reminders"][0]["done"],
        true
    );
    first["applyToSeries"] = json!(true);
    first["reminders"][0]["minutes"] = json!(10);
    call(
        &mut store,
        json!({"op":"updateCalendarEvent","id":id,"event":first}),
    )?;
    for e in store.reminder_events()?.as_array().unwrap() {
        assert_eq!(e["reminders"][0]["minutes"], 10);
    }
    call(&mut store, json!({"op":"deleteCalendarEvent","id":id}))?;
    assert_eq!(store.reminder_events()?.as_array().unwrap().len(), 1);
    Ok(())
}

#[test]
fn legacy_series_keep_their_ids_and_spacing_on_scoped_edits() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("old-calendar"))?;
    login(&mut store, "A");
    let mut event = test_event();
    event["occurrences"] = json!(3);
    event["repeatDays"] = json!(7);
    call(
        &mut store,
        json!({"op":"createCalendarEvent","event":event}),
    )?;
    let rows = store.event_rows("ORDER BY start", &[])?;
    let mut next = rows[1].clone();
    next["scope"] = json!("future");
    next["start"] = json!("2024-03-08T10:00");
    next["end"] = json!("2024-03-08T11:00");
    call(
        &mut store,
        json!({"op":"updateCalendarEvent","id":rows[1]["id"],"event":next}),
    )?;

    let changed = store.event_rows("ORDER BY start", &[])?;
    assert_eq!(changed[0], rows[0]);
    assert_eq!(changed[2]["id"], rows[2]["id"]);
    assert_eq!(changed[2]["start"], "2024-03-15T10:00");
    call(
        &mut store,
        json!({"op":"changeOccurrence","scope":"future","id":rows[1]["id"]}),
    )?;
    assert_eq!(store.event_rows("", &[])?, json!([rows[0]]));
    Ok(())
}

#[test]
fn journal_photos_commit_with_the_entry_and_roll_back_on_conflict() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("journal"))?;
    login(&mut store, "A");
    let id = "2026-03-01";
    let entry = json!({"id":id,"body":"day","mood":3,"tags":["trip"],"photos":[{"id":"photo","caption":"sea"}]});
    let photo = json!({"id":"photo","parent":id,"data":"data:image/png;base64,iVBORw0KGgo=","thumb":"data:image/jpeg;base64,/9j/"});
    let mut batch = json!({"op":"recordBatch","changes":[
        {"kind":"diary_entries","id":id,"previous":null,"row":entry},
        {"kind":"diary_photos","id":"photo","previous":null,"row":photo}
    ]});
    call(&mut store, batch.clone())?;
    batch["changes"][0]["previous"] = entry.clone();
    batch["changes"][0]["row"]["body"] = json!("new");
    assert!(call(&mut store, batch).is_err());
    assert_eq!(store.list_records("diary_entries")?, json!([entry]));
    assert_eq!(store.list_records("diary_photos")?, json!([photo]));
    let mut trimmed = entry.clone();
    trimmed["photos"] = json!([]);
    call(
        &mut store,
        json!({"op":"compareRecord","kind":"diary_entries","id":id,"previous":entry,"row":trimmed}),
    )?;
    assert_eq!(store.list_records("diary_photos")?, json!([]));
    Ok(())
}

fn document_names(folder: &Value) -> Vec<&str> {
    folder["documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|doc| doc["name"].as_str().unwrap())
        .collect()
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
    assert!(store.settings()?.ui_animations);
    assert!(!store.settings()?.auto_check_updates);

    let mut settings = store.snapshot()?["settings"].clone();
    settings["autoCheckUpdates"] = json!(true);
    settings["uiSounds"] = json!(false);
    settings["uiAnimations"] = json!(false);
    call(&mut store, json!({"op":"settings","settings":settings}))?;
    let restored = Store::open(temp.path().join("app"))?.settings()?;
    assert!(restored.auto_check_updates);
    assert!(!restored.ui_sounds);
    assert!(!restored.ui_animations);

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
        document_names(&list[1]),
        ["Tasks.todo.json", "A.md", "Map.inote.json"]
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
    assert_eq!(list[0]["path"], "Work");
    assert_eq!(list[0]["name"], "Work");
    assert_eq!(list[0]["pinned"], true);
    assert_eq!(
        document_names(&list[0]),
        ["Tasks.todo.json", "Notes.md", "Map.inote.json"]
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
fn sequence_documents_keep_source_and_unfinished_drafts() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    login(&mut store, "Alice");
    call(&mut store, json!({"op":"createFolder","name":"API"}))?;
    call(
        &mut store,
        json!({"op":"createDocument","folder":"API","name":"Вход.mmd"}),
    )?;
    let read = json!({"op":"read","folder":"API","name":"Вход.mmd"});
    assert_eq!(call(&mut store, read.clone())?, "sequenceDiagram");
    assert_eq!(
        document_names(&call(&mut store, json!({"op":"list"}))?[0]),
        ["Вход.mmd"]
    );

    for source in [
        "sequenceDiagram\r\n    Alice->>API: Вход\r\n",
        "",
        "flowchart LR\nA-->B",
        "sequenceDiagram\n    Alice->>",
    ] {
        call(
            &mut store,
            json!({"op":"save","folder":"API","name":"Вход.mmd","content":source}),
        )?;
        assert_eq!(call(&mut store, read.clone())?, source);
    }

    let rename = |to: &str| json!({"op":"renameDocument","folder":"API","name":"Вход.mmd","to":to});
    assert!(call(&mut store, rename("Auth.md")).is_err());
    call(&mut store, rename("Auth.mmd"))?;
    assert!(call(&mut store, read).is_err());
    assert_eq!(
        call(
            &mut store,
            json!({"op":"properties","folder":"API","name":"Auth.mmd"})
        )?["size"],
        "sequenceDiagram\n    Alice->>".len()
    );

    call(
        &mut store,
        json!({"op":"deleteDocument","folder":"API","name":"Auth.mmd"}),
    )?;
    assert_eq!(
        call(&mut store, json!({"op":"list"}))?[0]["documents"],
        json!([])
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
    let draft = "sequenceDiagram\n    participant Клиент\n    Клиент->>";
    call(
        &mut store,
        json!({"op":"createDocument","folder":"Проект","name":"API.mmd"}),
    )?;
    call(
        &mut store,
        json!({"op":"save","folder":"Проект","name":"API.mmd","content":draft}),
    )?;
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
    for name in ["API.mmd", "API (2).mmd", "API (3).mmd"] {
        assert_eq!(
            call(
                &mut store,
                json!({"op":"read","folder":"Проект","name":name})
            )?,
            draft
        );
    }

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
    assert_eq!(board["version"], 3);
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
            && document_names(folder).contains(&"Sprint.todo.json")));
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
        ("/version", json!(4)),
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
    assert_eq!(empty["version"], 3);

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
        ("/version", json!(4)),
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

#[test]
fn nested_moves_keep_metadata_and_isolate_branches() -> Result<()> {
    let temp = tempdir()?;
    let path = temp.path().join("app");
    let mut store = Store::open(path.clone())?;
    let id = login(&mut store, "Alice");

    for name in ["Л%_", "Л%_2", "Target"] {
        call(&mut store, json!({"op":"createFolder","name":name}))?;
    }
    call(
        &mut store,
        json!({"op":"createFolder","parent":"Л%_","name":"B"}),
    )?;
    call(
        &mut store,
        json!({"op":"createFolder","parent":"Л%_/B","name":"C"}),
    )?;
    call(
        &mut store,
        json!({"op":"createDocument","folder":"Л%_/B/C","name":"Note.md"}),
    )?;
    call(
        &mut store,
        json!({"op":"save","folder":"Л%_/B/C","name":"Note.md","content":"1234"}),
    )?;
    call(
        &mut store,
        json!({"op":"setFolderPinned","folder":"Л%_/B/C","pinned":true}),
    )?;
    let prefs = json!({"view":"tiles","sort":"name"});
    call(
        &mut store,
        json!({"op":"setFolderPreferences","folder":"Л%_/B/C","preferences":prefs}),
    )?;
    store
        .db
        .execute("UPDATE items SET created=123 WHERE profile=?", [&id])?;

    for destination in ["Л%_", "Л%_/B/C", "../Target", "Л%_//B", "/Target", "Л%_\\B"] {
        assert!(call(
            &mut store,
            json!({"op":"moveItem","folder":"Л%_","destination":destination})
        )
        .is_err());
    }
    assert!(call(
        &mut store,
        json!({"op":"createFolder","parent":"Л%_","name":"bad/path"})
    )
    .is_err());
    assert!(call(
        &mut store,
        json!({"op":"moveItem","folder":"Л%_/B/C","name":"Note.md","destination":null})
    )
    .is_err());
    assert!(store.run(Some("wrong"), Request::List, None).is_err());

    let properties = call(&mut store, json!({"op":"properties","folder":"Л%_"}))?;
    assert_eq!(properties["fileCount"], 1);
    assert_eq!(properties["size"], 4);

    call(
        &mut store,
        json!({"op":"renameFolder","name":"Л%_","to":"Root"}),
    )?;
    call(
        &mut store,
        json!({"op":"moveItem","folder":"Root/B","destination":"Target"}),
    )?;
    drop(store);
    let mut store = Store::open(path)?;
    login(&mut store, "Alice");

    let list = call(&mut store, json!({"op":"list"}))?;
    assert_eq!(list[0]["path"], "Target/B/C");
    assert_eq!(list[0]["name"], "C");
    assert_eq!(list[0]["preferences"], prefs);
    assert_eq!(list[0]["createdAt"], 123);
    assert_eq!(
        list[0]["documents"][0],
        json!({"name":"Note.md","createdAt":123,"size":4,"openedAt":null,"uid":list[0]["documents"][0]["uid"]})
    );
    assert!(list
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == "Л%_2" && f["createdAt"] == 123));

    call(
        &mut store,
        json!({"op":"createDocument","folder":"Root","name":"Note.md"}),
    )?;
    let movement =
        json!({"op":"moveItem","folder":"Target/B/C","name":"Note.md","destination":"Root"});
    assert!(call(&mut store, movement.clone()).is_err());
    call(
        &mut store,
        json!({"op":"deleteDocument","folder":"Root","name":"Note.md"}),
    )?;
    call(&mut store, movement)?;
    assert_eq!(
        call(
            &mut store,
            json!({"op":"read","folder":"Root","name":"Note.md"})
        )?,
        "1234"
    );
    assert_eq!(
        call(
            &mut store,
            json!({"op":"properties","folder":"Root","name":"Note.md"})
        )?["createdAt"],
        123
    );

    call(
        &mut store,
        json!({"op":"moveItem","folder":"Target/B","destination":null}),
    )?;
    call(&mut store, json!({"op":"deleteFolder","name":"B"}))?;
    assert_eq!(store.db.query_row("SELECT count(*) FROM items WHERE folder IN ('B','B/C','Target/B/C','Root/B/C','Л%_/B/C')",[], |r|r.get::<_,i64>(0))?,0);
    Ok(())
}

#[test]
fn all_formats_move_between_siblings_without_overwriting_files() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    login(&mut store, "One");
    populate(&mut store);

    for name in ["Source", "Destination"] {
        call(
            &mut store,
            json!({"op":"createFolder", "name":name, "parent":"Проект"}),
        )?;
    }

    let from = "Проект/Source";
    let to = "Проект/Destination";
    for name in [
        "File.md",
        "File.mmd",
        "File.inote.json",
        "File.todo.json",
        "File.table.json",
        "File.mind.json",
        "File.canvas.json",
        "File.gantt.json",
        "File.erd.json",
        "File.slides.json",
        "File.notebook.json",
    ] {
        call(
            &mut store,
            json!({"op":"createDocument","folder":from,"name":name}),
        )?;
        let read = json!({"op":"read","folder":from,"name":name});
        let content = call(&mut store, read.clone())?;
        call(
            &mut store,
            json!({"op":"save","folder":from,"name":name,"content":content}),
        )?;
        call(
            &mut store,
            json!({"op":"moveItem","folder":from,"name":name,"destination":to}),
        )?;
        assert!(call(&mut store, read).is_err());
        assert_eq!(
            call(&mut store, json!({"op":"read","folder":to,"name":name}))?,
            content
        );
    }

    call(
        &mut store,
        json!({"op":"createFolder","parent":from,"name":"Destination"}),
    )?;
    assert!(call(
        &mut store,
        json!({"op":"moveItem","folder":to,"destination":from})
    )
    .is_err());
    assert_eq!(
        call(&mut store, json!({"op":"properties","folder":to}))?["fileCount"],
        11
    );
    Ok(())
}

#[test]
fn studio_links_rebase_on_repeated_import_and_keep_recents_local() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    let profile = login(&mut store, "Author");
    call(&mut store, json!({"op":"createFolder","name":"Folder"}))?;
    for name in ["Note.md", "Canvas.canvas.json"] {
        call(
            &mut store,
            json!({"op":"createDocument","folder":"Folder","name":name}),
        )?;
    }

    let target = |store: &mut Store, name: &str| -> Result<Value> {
        let list = call(store, json!({"op":"list"}))?;
        Ok(list[0]["documents"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["name"] == name)
            .unwrap()
            .clone())
    };
    let uid = target(&mut store, "Note.md")?["uid"].clone();
    assert!(uid.as_str().is_some_and(|s| !s.is_empty()));
    let canvas = json!({"version":1,"objects":[{"id":"a","kind":"file","link":uid,"x":1,"y":1,"width":200,"height":120,"size":12,"stroke":"#222222","fill":"#ffffff","text":"","group":"","angle":0,"src":"","bold":false}]});
    call(
        &mut store,
        json!({"op":"save","folder":"Folder","name":"Canvas.canvas.json","content":canvas.to_string()}),
    )?;
    let at = call(
        &mut store,
        json!({"op":"markOpened","folder":"Folder","name":"Note.md"}),
    )?;
    call(
        &mut store,
        json!({"op":"renameDocument","folder":"Folder","name":"Note.md","to":"Renamed.md"}),
    )?;
    let renamed = target(&mut store, "Renamed.md")?;
    assert_eq!(renamed["uid"], uid);
    assert_eq!(renamed["openedAt"], at);

    let path = temp.path().join("studio.zip");
    store.run(Some(&profile), Request::ExportZip, Some(&path))?;
    for i in 2..=3 {
        store.run(Some(&profile), Request::ImportZip, Some(&path))?;
        let copied = target(&mut store, &format!("Renamed ({i}).md"))?;
        assert_ne!(copied["uid"], uid);
        assert!(copied["openedAt"].is_null());
        let serialized = call(
            &mut store,
            json!({"op":"read","folder":"Folder","name":format!("Canvas ({i}).canvas.json")}),
        )?;
        let copy: Value = serde_json::from_str(serialized.as_str().unwrap())?;
        assert_eq!(copy["objects"][0]["link"], copied["uid"]);
    }

    Ok(())
}

#[test]
fn desktop_clock_preferences_are_optional_and_profile_scoped() -> Result<()> {
    let temp = tempdir()?;
    let path = temp.path().join("app");
    let mut store = Store::open(path.clone())?;
    login(&mut store, "One");

    let kind = "timer_preferences";
    let mut prefs =
        json!({"id":"prefs","sound":true,"showTimer":false,"showWatch":true,"volume":0.45});
    store.save_record(kind, prefs.clone())?;

    for key in ["desktopTimer", "desktopWatch"] {
        let mut bad = prefs.clone();
        bad[key] = json!("false");
        assert!(store.save_record(kind, bad).is_err());
    }

    prefs["desktopTimer"] = json!(true);
    prefs["desktopWatch"] = json!(false);
    store.save_record(kind, prefs.clone())?;
    call(&mut store, json!({"op":"logout"}))?;
    drop(store);

    let mut store = Store::open(path)?;
    login(&mut store, "Two");
    assert_eq!(store.list_records(kind)?, json!([]));
    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "One");
    assert_eq!(store.list_records(kind)?, json!([prefs]));
    Ok(())
}

#[test]
fn typing_texts_survive_restart_and_belong_to_one_profile() -> Result<()> {
    let temp = tempdir()?;
    let path = temp.path().join("app");
    let mut store = Store::open(path.clone())?;
    login(&mut store, "One");

    let row = json!({"id":"custom", "lang":"ru", "name":"Рассказ", "body":"Первая строка\nВторая строка"});

    for (field, invalid) in [("lang", "fr"), ("name", " "), ("body", "\n")] {
        let mut bad = row.clone();
        bad[field] = json!(invalid);
        assert!(store.save_record("typing_texts", bad).is_err());
    }

    store.save_record("typing_texts", row.clone())?;
    let mut prefs =
        json!({"id":"prefs","lang":"ru","mode":"custom","keys":true,"count":25,"length":60});
    store.save_record("typing_preferences", prefs.clone())?;
    prefs["textRu"] = json!("custom");
    store.save_record("typing_preferences", prefs.clone())?;
    call(&mut store, json!({"op":"logout"}))?;
    drop(store);

    let mut store = Store::open(path)?;
    login(&mut store, "Two");
    assert_eq!(store.list_records("typing_texts")?, json!([]));
    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "One");
    assert_eq!(store.list_records("typing_texts")?, json!([row]));
    assert_eq!(store.list_records("typing_preferences")?, json!([prefs]));

    store.delete_record("typing_texts", "custom")?;
    assert_eq!(store.list_records("typing_texts")?, json!([]));
    Ok(())
}

#[test]
fn paused_tracking_reopens_and_resumes_with_the_same_task() -> Result<()> {
    let temp = tempdir()?;
    let root = temp.path().join("time");
    let mut store = Store::open(root.clone())?;
    login(&mut store, "A");
    store.save_record(
        "time_projects",
        json!({"id":"p","name":"Dev","archived":false,"color":"#884422"}),
    )?;
    let task = json!({"uid":"board-id","number":41});
    let mut first = json!({"id":"one","parent":"p","start":100,"end":300,"notes":"Dev","task":task,"paused":true,"session":"one"});
    store.save_record("time_entries", first.clone())?;
    drop(store);

    let mut store = Store::open(root)?;
    login(&mut store, "A");
    assert_eq!(store.list_records("active_time")?, json!([first]));
    let next = json!({"id":"two","parent":"p","start":400,"end":null,"notes":"Dev","task":task,"session":"one"});
    assert!(store.save_record("time_entries", next.clone()).is_err());
    let paused = first.clone();
    first["paused"] = json!(false);
    call(
        &mut store,
        json!({"op":"recordBatch","changes":[
            {"kind":"time_entries","id":"one","previous":paused,"row":first},
            {"kind":"time_entries","id":"two","previous":null,"row":next}
        ]}),
    )?;
    assert_eq!(store.list_records("active_time")?, json!([next]));
    let totals = call(
        &mut store,
        json!({"op":"todaySummary","date":"2026-03-01","start":100,"end":500}),
    )?;
    assert_eq!(totals["times"][0]["ms"], 300);
    Ok(())
}

#[test]
fn today_summary_is_profile_scoped_and_clips_work_to_the_local_day() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    login(&mut store, "One");
    for tool in ["today", "library", "typing", "timeTracking"] {
        call(
            &mut store,
            json!({"op":"setToolFavorite","tool":tool,"favorite":true}),
        )?;
    }
    for (kind, row) in [
        (
            "time_projects",
            json!({"id":"p","name":"Writing","color":"#126aaa","archived":false}),
        ),
        (
            "time_entries",
            json!({"id":"1","parent":"p","start":100,"end":300,"notes":"A"}),
        ),
        (
            "time_entries",
            json!({"id":"2","parent":"p","start":350,"end":null,"notes":"B"}),
        ),
        (
            "library_items",
            json!({"id":"a","name":"Моя книга","kind":"book","status":"current","progress":3,"total":110,"season":1,"rating":8,"cover":""}),
        ),
        (
            "typing_results",
            json!({"id":"r","lang":"ru","at":222,"seconds":10,"speed":120,"accuracy":95,"errors":{},"graph":[120]}),
        ),
        (
            "diary_entries",
            json!({"id":"2026-12-19","body":"Good","mood":1}),
        ),
        (
            "finance_transactions",
            json!({"id":"t","date":"2026-12-03","category":"home","cents":-455}),
        ),
        (
            "finance_accounts",
            json!({"id":"bank","type":"card","name":"Bank","archived":false,"opening":0,"color":"#335599"}),
        ),
        (
            "finance_transactions",
            json!({"id":"move","account":"main","to":"bank","date":"2026-12-05","category":"other","cents":-10000}),
        ),
    ] {
        call(&mut store, json!({"op":"saveRecord","kind":kind,"row":row}))?;
    }

    assert!(call(&mut store,json!({"op":"saveRecord","kind":"time_entries","row":{"id":"3","parent":"p","start":400,"end":null,"notes":"C"}})).is_err());
    let request = json!({"op":"todaySummary","date":"2026-12-19","start":200,"end":400});
    let data = call(&mut store, request.clone())?;
    assert_eq!(data["times"][0]["ms"], 150);
    assert_eq!(data["library"][0], "Моя книга");
    assert_eq!(data["best"], 120);
    assert_eq!(data["expense"], 455);
    assert_eq!(data["diary"], true);
    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "Two");
    let empty = call(&mut store, request)?;
    assert_eq!(empty["times"], json!([]));
    assert_eq!(empty["library"], json!([]));
    assert_eq!(empty["diary"], false);

    Ok(())
}

#[test]
fn studio_rejects_bad_versions_cycles_and_broken_relationships() {
    for suffix in [
        ".table.json",
        ".mind.json",
        ".canvas.json",
        ".gantt.json",
        ".erd.json",
        ".slides.json",
        ".notebook.json",
    ] {
        let file = format!("test{suffix}");
        assert!(files::validate_content(&file, "{}").is_err());
        let mut v: Value = serde_json::from_str(&crate::documents::initial(suffix, "en")).unwrap();
        v["version"] = json!(2);
        assert!(files::validate_content(&file, &v.to_string()).is_err());
    }
    for bad in [
        json!({"version":1,"nextNumber":3,"tasks":[{"number":1,"title":"A","parent":2},{"number":2,"title":"B","parent":1}],"links":[]}),
        json!({"version":1,"nextNumber":3,"tasks":[{"number":1,"title":"A"},{"number":2,"title":"B"}],"links":[{"kind":"blocks","source":1,"target":2},{"kind":"blocks","source":2,"target":1}]}),
        json!({"version":1,"nextNumber":2,"tasks":[{"number":1,"title":"A","start":"2026-02-01","due":"2026-01-31"}],"links":[]}),
    ] {
        assert!(files::validate_content("file.gantt.json", &bad.to_string()).is_err());
    }
}

#[test]
fn nested_archives_preserve_empty_folders_and_rebase_exports() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    let id = login(&mut store, "One");
    let root = store.directory.join(&id);
    fs::create_dir_all(root.join("Проект/Sub/Empty"))?;
    fs::write(root.join("Проект/Sub/File.md"), "hello")?;

    let archive = temp.path().join("all.zip");
    store.run(Some(&id), Request::ExportZip, Some(&archive))?;
    store.run(
        Some(&id),
        Request::ExportFolder {
            folder: "Проект/Sub".into(),
        },
        Some(temp.path()),
    )?;
    call(&mut store, json!({"op":"clear"}))?;
    store.run(
        Some(&id),
        Request::ImportZip,
        Some(&temp.path().join("Sub.zip")),
    )?;
    assert!(root.join("Sub/Empty").is_dir());
    assert!(!root.join("Проект").exists());

    for _ in 0..2 {
        store.run(Some(&id), Request::ImportZip, Some(&archive))?;
    }
    assert!(root.join("Проект/Sub/Empty").is_dir());
    assert_eq!(
        fs::read_to_string(root.join("Проект/Sub/File (2).md"))?,
        "hello"
    );

    let mut zip = ZipWriter::new(fs::File::create(&archive)?);
    zip.start_file("Test/new.md", SimpleFileOptions::default())?;
    zip.start_file("Test/Sub/../bad.md", SimpleFileOptions::default())?;
    zip.finish()?;
    assert!(store
        .run(Some(&id), Request::ImportZip, Some(&archive))
        .is_err());
    assert!(!root.join("Test").exists());
    Ok(())
}

#[test]
fn layout_migrates_and_stays_with_its_profile() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().to_owned())?;
    let alice = login(&mut store, "Alice");

    for tool in ["calendar", "today"] {
        store.db.execute(
            "INSERT INTO favorite_tools VALUES(?,?)",
            params![alice, tool],
        )?;
    }
    assert_eq!(
        store.snapshot()?["favoriteTools"],
        json!(["today", "calendar"])
    );

    let mut order = personal::TOOLS.to_vec();
    order.swap(0, 1);
    let update =
        json!({"op":"setToolLayout","toolOrder":order,"favoriteTools":["calendar","today"]});
    call(&mut store, update.clone())?;

    for invalid in [json!(["timer", "timer"]), json!(["bad"])] {
        let mut bad = update.clone();
        bad["favoriteTools"] = invalid;
        assert!(call(&mut store, bad).is_err());
    }
    let mut invalid = update.clone();
    invalid["toolOrder"][0] = json!("today");
    assert!(call(&mut store, invalid).is_err());
    drop(store);

    let mut store = Store::open(temp.path().to_owned())?;
    login(&mut store, "Bob");
    assert_eq!(store.snapshot()?["favoriteTools"], json!([]));
    assert_eq!(store.snapshot()?["toolOrder"], json!(personal::TOOLS));
    assert!(store
        .run(Some(&alice), serde_json::from_value(update)?, None)
        .is_err());
    call(&mut store, json!({"op":"logout"}))?;
    login(&mut store, "Alice");
    call(&mut store, json!({"op":"clear"}))?;
    assert_eq!(store.snapshot()?["toolOrder"], json!(order));
    assert_eq!(
        store.snapshot()?["favoriteTools"],
        json!(["calendar", "today"])
    );
    call(&mut store, json!({"op":"logout"}))?;
    call(&mut store, json!({"op":"deleteProfile","id":alice}))?;
    assert_eq!(
        store
            .db
            .query_row("SELECT COUNT(*) FROM tool_order", [], |r| r
                .get::<_, i64>(0))?,
        0
    );
    Ok(())
}

#[test]
fn recurring_calendar_exception_and_split() -> Result<()> {
    let dir = tempdir()?;
    let mut ui = Store::open(dir.path().to_owned())?;
    login(&mut ui, "Calendar");
    let mut e = test_event();
    e["start"] = json!("2026-01-30T09:00");
    e["end"] = json!("2026-01-30T10:00");
    e["recurrence"] = json!({"frequency":"month","interval":1,"ordinal":-1});
    call(&mut ui, json!({"op":"createCalendarEvent","event":e}))?;
    let query = |ui: &Store| ui.list_events("2026-01-01T00:00", "2026-05-01T00:00");
    let items = query(&ui)?;
    assert_eq!(items[1]["start"], "2026-02-27T09:00");
    let id = items[1]["id"].as_str().unwrap();
    ui.delete_event(id)?;
    assert_eq!(query(&ui)?.as_array().unwrap().len(), 3);
    ui.change_series(id, None, "restore")?;
    let mut moved = items[1].clone();
    moved["start"] = json!("2026-02-28T09:00");
    moved["end"] = json!("2026-02-28T10:00");
    ui.change_series(id, Some(serde_json::from_value(moved)?), "one")?;
    let mut later = items[2].clone();
    later["start"] = json!("2026-03-27T11:00");
    later["end"] = json!("2026-03-27T12:00");
    ui.change_series(
        items[2]["id"].as_str().unwrap(),
        Some(serde_json::from_value(later)?),
        "future",
    )?;
    let out = query(&ui)?;
    assert_eq!(out[1]["start"], "2026-02-28T09:00");
    assert_eq!(out[3]["start"], "2026-04-24T11:00");
    assert_eq!(
        recurrence::preview(
            "2024-02-29",
            serde_json::from_value(json!({"frequency":"year","interval":1,"count":2}))?
        )?,
        json!(["2024-02-29", "2028-02-29"])
    );
    Ok(())
}
