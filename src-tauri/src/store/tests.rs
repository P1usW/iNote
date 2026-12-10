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

    for name in ["A.md", "Map.inote.json"] {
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
fn archive_round_trip_conflicts_and_rollback() -> Result<()> {
    let temp = tempdir()?;
    let mut store = Store::open(temp.path().join("app"))?;
    let id = login(&mut store, "One");
    let root = store.directory.join(id);
    populate(&mut store);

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
    assert!(other.join("Проект/Map (2).inote.json").exists());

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
