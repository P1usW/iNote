//! Exercise the real transport builders against an in-memory GitHub fixture.
//! No token is persisted and no request in these tests may leave the process.
use super::*;
use base64::prelude::BASE64_STANDARD;
use inote_core::store::Request;
use std::{cell::RefCell, collections::HashMap};

#[derive(Default)]
struct Repository {
    exists: bool,
    public: bool,
    head: usize,
    blobs: HashMap<String, Vec<u8>>,
    manifest: Option<String>,
    pending: Option<String>,
    conflict: bool,
    damaged: bool,
    offline: bool,
    no_installation: bool,
    revoked: bool,
    refreshes: usize,
}

thread_local! {
    static REPO:RefCell<Repository>=RefCell::new(Repository::default());
}

fn sha(n: usize) -> String {
    format!("{n:040x}")
}

pub(super) fn intercept(builder: &reqwest::blocking::RequestBuilder) -> Option<Result<Vec<u8>>> {
    let req = builder.try_clone().unwrap().build().unwrap();
    Some(REPO.with(|mock| mock.borrow_mut().reply(req)))
}

impl Repository {
    fn reply(&mut self, req: reqwest::blocking::Request) -> Result<Vec<u8>> {
        ensure!(!self.offline, "network");
        let body = req.body().and_then(|b| b.as_bytes()).unwrap_or_default();
        let path = req.url().path();
        if req.url().host_str() == Some("github.com") {
            match path {
                "/login/device/code" => {
                    assert_eq!(body, b"client_id=Iv1.example");
                    return Ok(serde_json::to_vec(
                        &json!({"device_code":"test-device","user_code":"1234","interval":5}),
                    )?);
                }
                "/login/oauth/access_token" => {
                    assert!(!String::from_utf8_lossy(body).contains("client_secret"));
                    if String::from_utf8_lossy(body).contains("grant_type=refresh_token") {
                        assert!(
                            String::from_utf8_lossy(body).contains("refresh_token=fake-refresh")
                        );
                        self.refreshes += 1;
                    }
                    return Ok(serde_json::to_vec(
                        &json!({"access_token":"fake-token","refresh_token":"fake-refresh","expires_in":28800}),
                    )?);
                }
                _ => panic!("unexpected authentication request"),
            }
        }
        assert_eq!(req.url().host_str(), Some("api.github.com"));
        ensure!(!self.revoked, "signIn");
        assert_eq!(req.headers()["authorization"], "Bearer fake-token");
        let body: Value = serde_json::from_slice(body).unwrap_or_default();
        let repo = json!({"name":"inote-data","description":"Encrypted iNote profile snapshots","id":9,"node_id":"repo","private":!self.public,"owner":{"id":12},"fork":false,"default_branch":"stable"});
        let path = path
            .strip_prefix("/repos/example/inote-data")
            .unwrap_or(path);
        let value = match path {
            "/user" => json!({"id":12,"login":"example"}),
            "/user/installations" if self.no_installation => json!({"installations":[]}),
            "/user/installations" => {
                json!({"installations":[{"account":{"id":12},"app_slug":"demo","permissions":{"contents":"write"}}]})
            }
            "/user/repos" => {
                assert_eq!(body["private"], true);
                assert_eq!(body["auto_init"], true);
                self.exists = true;
                repo
            }
            "" if self.exists => repo,
            "" => bail!("notFound"),
            "/branches/stable" => {
                json!({"commit":{"sha":sha(self.head),"commit":{"tree":{"sha":sha(400)}}}})
            }
            "/git/trees" => {
                if let Some(text) = body["tree"][0]["content"].as_str() {
                    assert!(!text.contains("Alice") && !text.contains("private words"));
                    let key = sha(self.blobs.len() + 100);
                    self.blobs.insert(key.clone(), text.as_bytes().to_vec());
                    self.pending = Some(key);
                    assert_eq!(body["base_tree"], sha(400));
                }
                json!({"sha":sha(500)})
            }
            "/git/blobs" => {
                let bytes = BASE64_STANDARD.decode(body["content"].as_str().unwrap())?;
                assert!(!String::from_utf8_lossy(&bytes).contains("private words"));
                let key = sha(self.blobs.len() + 100);
                self.blobs.insert(key.clone(), bytes);
                json!({"sha":key})
            }
            "/git/commits" => {
                assert_eq!(body["parents"][0], sha(self.head));
                json!({"sha":sha(self.head+1)})
            }
            "/graphql" => {
                let change = &body["variables"]["input"]["refUpdates"][0];
                assert_eq!(change["name"], "refs/heads/stable");
                assert_eq!(change["beforeOid"], sha(self.head));
                assert_eq!(change["afterOid"], sha(self.head + 1));
                assert_eq!(change["force"], false);
                if self.conflict {
                    self.head += 2;
                    return Ok(serde_json::to_vec(
                        &json!({"errors":[{"message":"stale"}]}),
                    )?);
                }
                self.head += 1;
                self.manifest = self.pending.take();
                json!({"data":{"updateRefs":{"clientMutationId":null}}})
            }
            _ if path.starts_with("/git/trees/") => {
                let mut tree = vec![json!({"path":"README.md"})];
                if let Some(id) = &self.manifest {
                    tree.push(json!({"path":"inote.v1.json","type":"blob","sha":id}));
                }
                json!({"truncated":false,"tree":tree})
            }
            _ if path.starts_with("/git/blobs/") => {
                let id = path.trim_start_matches("/git/blobs/");
                let mut bytes = self.blobs[id].clone();
                if self.damaged && self.manifest.as_deref() != Some(id) {
                    bytes[0] ^= 1;
                }
                return Ok(bytes);
            }
            _ => panic!("unexpected request {path}"),
        };
        Ok(serde_json::to_vec(&value)?)
    }
}

fn connect(service: &SyncService, store: &Shared) -> Result<()> {
    let action = serde_json::from_value(json!({"op":"connect"}))?;
    assert_eq!(
        execute(service.clone(), store.clone(), None, action)?["code"],
        "1234"
    );
    service
        .account
        .lock()
        .unwrap()
        .pending
        .as_mut()
        .unwrap()
        .next = 0;
    execute(service.clone(), store.clone(), None, Action::Poll)?;
    Ok(())
}

#[test]
fn github_app_is_configured_by_the_build() {
    use auth::Registration;

    assert!(Registration::new(None, Some("demo")).is_none());
    assert!(Registration::new(Some("Iv1.example"), Some(" ")).is_none());
    assert!(Registration::new(Some("Iv1.example"), Some("https://github.com/apps/demo")).is_none());
    let app = Registration::new(Some(" Iv1.example "), Some(" inote-sync ")).unwrap();
    assert_eq!(app.client, "Iv1.example");
    assert_eq!(app.slug, "inote-sync");
}

#[test]
fn encrypted_exchange_versions_and_conflicts() -> Result<()> {
    keyring::set_default_credential_builder(keyring::mock::default_credential_builder());
    let dir = tempfile::tempdir()?;
    let a = Arc::new(Mutex::new(Store::open(dir.path().join("a"))?));
    let b = Arc::new(Mutex::new(Store::open(dir.path().join("b"))?));
    let mut left = SyncService::new(&dir.path().join("a"));
    let mut right = SyncService::new(&dir.path().join("b"));
    left.app = None;
    let missing = execute(left.clone(), a.clone(), None, Action::Info)?;
    assert_eq!(missing["configured"], false);
    assert_eq!(
        execute(left.clone(), a.clone(), None, Action::Connect)
            .unwrap_err()
            .to_string(),
        "configuration"
    );

    left.app = auth::Registration::new(Some("Iv1.example"), Some("demo"));
    right.app = left.app;
    let first = |action| execute(left.clone(), a.clone(), None, action);
    let info = first(Action::Info)?;
    assert_eq!(info["configured"], true);
    assert!(info.get("client").is_none());
    first(Action::Connect)?;
    first(Action::Cancel)?;
    assert_eq!(first(Action::Poll).unwrap_err().to_string(), "expired");
    connect(&left, &a)?;
    REPO.with(|r| r.borrow_mut().no_installation = true);
    assert_eq!(first(Action::Check)?["state"], "install");
    assert_eq!(first(Action::Create).unwrap_err().to_string(), "access");
    REPO.with(|r| r.borrow_mut().no_installation = false);
    left.account.lock().unwrap().credentials.until = 0;
    assert_eq!(first(Action::Check)?["state"], "missing");
    REPO.with(|r| assert_eq!(r.borrow().refreshes, 1));
    first(Action::Create)?;
    assert_eq!(first(Action::Check)?["state"], "new");
    let recovery = vault::recovery_code()?;
    let password = "private words";
    first(Action::Setup {
        password: password.into(),
        recovery: recovery.clone(),
    })?;

    let id = lock(&a)?.run(
        None,
        Request::Login {
            login: "Alice".into(),
        },
        None,
    )?["active"]
        .as_str()
        .unwrap()
        .to_owned();
    let send = |action| execute(left.clone(), a.clone(), Some(id.clone()), action);
    let change = |n| {
        lock(&a)?.run(
            Some(&id),
            Request::SaveRecord {
                kind: "diary_entries".into(),
                row: json!({"id":"2026-01-02","mood":1,"body":format!("private words {n}")}),
            },
            None,
        )
    };
    change(1)?;
    let recording = json!({"id":"clip", "at":1234, "name":"private words audio",
        "duration":1200,"mime":"audio/webm","data":"YWJj"});
    let clocks = json!({"id":"prefs","base":"Asia/Novosibirsk","cities":[
        {"zone":"Asia/Novosibirsk","from":540,"to":1080,"today":true}
    ]});
    for (kind, row) in [
        ("recordings", recording.clone()),
        ("world_clocks", clocks.clone()),
    ] {
        lock(&a)?.run(
            Some(&id),
            Request::SaveRecord {
                kind: kind.into(),
                row,
            },
            None,
        )?;
    }
    let event = serde_json::from_value(json!({
        "title":"Train","description":"","start":"2026-03-22T11:00","end":"2026-03-22T12:00",
        "allDay":false,"color":"#b6e4d3","reminders":[
            {"id":"35d6fbcd-cff8-4f4b-85a8-807693a21e5d","minutes":120,"until":1774152900000_u64}
        ]
    }))?;
    lock(&a)?.run(Some(&id), Request::CreateCalendarEvent { event }, None)?;

    lock(&a)?.run(
        Some(&id),
        Request::Capture {
            id: "0aa45c13-41be-4224-9f22-55fdb5505135".into(),
            text: "private words inbox".into(),
        },
        None,
    )?;
    send(Action::Export { seen: None })?;
    let initial = send(Action::Check)?["profiles"][0]["snapshot"]
        .as_str()
        .unwrap()
        .to_owned();
    send(Action::Export {
        seen: Some(initial.clone()),
    })?;
    REPO.with(|r| assert_eq!(r.borrow().head, 2));

    connect(&right, &b)?;
    let receive = |action| execute(right.clone(), b.clone(), None, action);
    assert_eq!(receive(Action::Check)?["state"], "locked");
    assert!(receive(Action::Unlock {
        secret: "wrong".into(),
        recovery: false
    })
    .is_err());
    receive(Action::Unlock {
        secret: recovery,
        recovery: true,
    })?;
    let import = || Action::Import {
        id: id.clone(),
        seen: initial.clone(),
        revision: None,
        rename: None,
    };
    REPO.with(|r| r.borrow_mut().damaged = true);
    assert!(receive(import()).is_err());
    assert!(lock(&b)?.transfer_state(None, &id, 9)?.revision.is_none());
    REPO.with(|r| r.borrow_mut().damaged = false);
    receive(import())?;
    lock(&b)?.run(
        None,
        Request::Login {
            login: "Alice".into(),
        },
        None,
    )?;
    assert_eq!(
        lock(&b)?.run(Some(&id), Request::Inbox, None)?[0]["text"],
        "private words inbox"
    );
    assert_eq!(
        lock(&b)?.run(
            Some(&id),
            Request::Recordings {
                id: Some("clip".into())
            },
            None
        )?,
        recording
    );
    assert_eq!(
        lock(&b)?.run(
            Some(&id),
            Request::ListRecords {
                kind: "world_clocks".into()
            },
            None
        )?[0],
        clocks
    );
    assert_eq!(
        lock(&b)?.run(Some(&id), Request::ListReminders, None)?[0]["reminders"][0]["until"],
        1774152900000_u64
    );
    lock(&b)?.run(Some(&id), Request::Logout, None)?;
    assert_eq!(receive(Action::Check)?["profiles"][0]["behind"], 0);
    let mut last = initial.clone();
    for n in 2..=4 {
        change(n)?;
        send(Action::Export { seen: Some(last) })?;
        last = send(Action::Check)?["profiles"][0]["snapshot"]
            .as_str()
            .unwrap()
            .to_owned();
    }
    assert_eq!(receive(Action::Check)?["profiles"][0]["behind"], 3);
    REPO.with(|r| r.borrow_mut().offline = true);
    assert_eq!(receive(import()).unwrap_err().to_string(), "network");
    REPO.with(|r| r.borrow_mut().offline = false);
    REPO.with(|r| r.borrow_mut().revoked = true);
    assert_eq!(receive(Action::Check).unwrap_err().to_string(), "signIn");
    REPO.with(|r| r.borrow_mut().revoked = false);
    assert_eq!(receive(Action::Check)?["profiles"][0]["behind"], 3);
    assert!(send(Action::Export {
        seen: Some(initial)
    })
    .is_err());
    change(5)?;
    REPO.with(|r| r.borrow_mut().conflict = true);
    assert_eq!(
        send(Action::Export { seen: Some(last) })
            .unwrap_err()
            .to_string(),
        "changed"
    );
    assert_eq!(
        send(Action::Check)?["profiles"][0]["local"]["possiblyChanged"],
        true
    );
    receive(Action::Disconnect)?;
    connect(&right, &b)?;
    receive(Action::Unlock {
        secret: password.into(),
        recovery: false,
    })?;

    // Committing another profile must not advance Alice's history.
    REPO.with(|r| r.borrow_mut().conflict = false);
    lock(&a)?.run(Some(&id), Request::Logout, None)?;
    let bob = lock(&a)?.run(
        None,
        Request::Login {
            login: "Bob".into(),
        },
        None,
    )?["active"]
        .as_str()
        .unwrap()
        .to_owned();
    execute(
        left.clone(),
        a.clone(),
        Some(bob),
        Action::Export { seen: None },
    )?;
    let result = receive(Action::Check)?;
    let profiles = result["profiles"].as_array().unwrap();
    assert_eq!(profiles.len(), 2);
    let alice = profiles.iter().find(|row| row["id"] == id).unwrap();
    assert_eq!(alice["version"], 4);
    assert_eq!(alice["behind"], 3);

    REPO.with(|r| r.borrow_mut().public = true);
    assert_eq!(
        receive(Action::Check).unwrap_err().to_string(),
        "unsafeRepo"
    );
    Ok(())
}
