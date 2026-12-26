mod auth;
mod github;
#[cfg(test)]
mod tests;
mod vault;

use crate::Shared;
use anyhow::{anyhow, bail, ensure, Result};
use base64::{prelude::BASE64_URL_SAFE_NO_PAD as B64, Engine};
use github::Api;
use inote_core::store::{transfer::ProfileData, Store};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::State;
use vault::{Index, Vault};

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone)]
pub struct SyncService {
    account: Arc<Mutex<auth::Account>>,
    app: Option<auth::Registration>,
}

impl SyncService {
    pub fn new(directory: &std::path::Path) -> Self {
        Self {
            account: Arc::new(Mutex::new(auth::Account::new(directory))),
            app: auth::Registration::new(
                option_env!("INOTE_GITHUB_CLIENT_ID"),
                option_env!("INOTE_GITHUB_APP_SLUG"),
            ),
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Action {
    Info,
    Connect,
    Poll,
    Cancel,
    Disconnect,
    Check,
    Create,
    Generate,
    Setup {
        password: String,
        recovery: String,
    },
    Unlock {
        secret: String,
        recovery: bool,
    },
    Export {
        seen: Option<String>,
    },
    Import {
        id: String,
        seen: String,
        revision: Option<i64>,
        rename: Option<String>,
    },
}

fn lock(store: &Shared) -> Result<MutexGuard<'_, Store>> {
    store.lock().map_err(|_| anyhow!("storage"))
}

fn validate(store: &Shared, profile: Option<&str>) -> Result<()> {
    ensure!(
        lock(store)?.active_profile().ok() == profile,
        "sessionChanged"
    );
    Ok(())
}

fn execute(
    service: SyncService,
    store: Shared,
    profile: Option<String>,
    action: Action,
) -> Result<Value> {
    let mut account = service.account.lock().map_err(|_| anyhow!("storage"))?;
    let expected = profile.as_deref();
    validate(&store, expected)?;
    account.load();
    match action {
        Action::Info => {
            let c = &account.credentials;
            return Ok(json!({
                "login": c.login,
                "saved": account.saved,
                "configured": service.app.is_some(),
                "slug": service.app.map(|app| app.slug),
            }));
        }
        Action::Disconnect => {
            account.disconnect()?;
            return Ok(Value::Null);
        }
        Action::Cancel => {
            account.cancel();
            return Ok(Value::Null);
        }
        Action::Generate => return Ok(json!(vault::recovery_code()?)),
        Action::Connect => {
            let app = service.app.ok_or_else(|| anyhow!("configuration"))?;
            return account.begin(&github::client()?, app);
        }
        Action::Poll => return account.poll(&github::client()?),
        _ => (),
    }
    let app = service.app.ok_or_else(|| anyhow!("configuration"))?;
    ensure!(account.credentials.client == app.client, "signIn");
    let http = github::client()?;
    account.refresh(&http)?;
    let c = &account.credentials;
    let api = Api {
        client: &http,
        token: &c.access,
        login: &c.login,
        owner: c.owner,
    };
    if c.repo.is_none() && !api.installed(app.slug)? {
        ensure!(matches!(action, Action::Check), "access");
        return Ok(json!({"state":"install"}));
    }
    if matches!(action, Action::Create) {
        ensure!(c.repo.is_none(), "unsafeRepo");
        let id = api.create()?;
        account.credentials.repo = Some(id);
        account.persist();
        return Ok(Value::Null);
    }
    let head = match api.head(c.repo) {
        Err(e)
            if e.to_string() == "notFound"
                && matches!(action, Action::Check)
                && c.repo.is_none() =>
        {
            return Ok(json!({"state":"missing"}))
        }
        result => result?,
    };
    let repo = head.id;
    validate(&store, expected)?;
    if let Action::Setup { password, recovery } = action {
        ensure!(head.vault.is_none() && c.key.is_none(), "changed");
        let (vault, key) = Vault::create(repo, &password, &recovery)?;
        api.publish(&head, &vault, &Index::new())?;
        account.credentials.repo = Some(repo);
        account.credentials.key = Some(B64.encode(key.as_ref()));
        account.persist();
        return Ok(Value::Null);
    }
    let Some(vault) = head.vault.as_ref() else {
        ensure!(
            c.key.is_none() && matches!(action, Action::Check),
            "changed"
        );
        return Ok(json!({"state":"new"}));
    };
    if let Action::Unlock { secret, recovery } = action {
        let key = vault.unlock(repo, &secret, recovery)?;
        vault.read(repo, &key)?;
        account.credentials.repo = Some(repo);
        account.credentials.key = Some(B64.encode(key.as_ref()));
        account.persist();
        return Ok(Value::Null);
    }
    let Some(secret) = c.key.as_deref() else {
        ensure!(matches!(action, Action::Check), "unlock");
        return Ok(json!({"state":"locked"}));
    };
    let key = vault::decode_key(secret)?;
    let index = vault.read(repo, &key)?;
    match action {
        Action::Check => {
            let mut profiles = Vec::new();
            for (id, remote) in index {
                let local = lock(&store)?.transfer_state(expected, &id, repo)?;
                let behind = remote.behind(local.base.as_deref());
                profiles.push(
                    json!({"id":id,"login":remote.login,"version":remote.history.len(),
                    "snapshot":remote.latest(),"at":remote.at,"behind":behind,"local":local}),
                );
            }
            Ok(json!({"state":"ready","profiles":profiles}))
        }
        Action::Export { seen } => {
            let id = expected.ok_or_else(|| anyhow!("sessionChanged"))?;
            let prior = index.get(id);
            ensure!(
                prior.map(vault::Entry::latest) == seen.as_deref(),
                "changed"
            );
            let (data, local) = lock(&store)?.export_profile(id, repo)?;
            let mut updated = vault.clone();
            let mut index = index;
            let entry = vault::Entry::build(&data, &key, index.get(id), |bytes| api.upload(bytes))?;
            validate(&store, expected)?;
            if let Some(entry) = entry {
                index.insert(id.into(), entry);
                updated.update(repo, &key, &index)?;
                api.publish(&head, &updated, &index)?;
            } else {
                api.ensure_current(&head)?;
            }
            lock(&store)?.published(
                id,
                repo,
                index[id].latest(),
                local.revision.ok_or_else(|| anyhow!("sessionChanged"))?,
            )?;
            Ok(Value::Null)
        }
        Action::Import {
            id,
            seen,
            revision,
            rename,
        } => {
            let entry = index.get(&id).ok_or_else(|| anyhow!("changed"))?;
            ensure!(entry.latest() == seen, "changed");
            let data = entry.download(&id, &key, |sha| api.blob(sha))?;
            api.ensure_current(&head)?;
            lock(&store)?.import_profile(
                expected,
                data,
                rename.as_deref(),
                revision,
                repo,
                &seen,
            )?;
            Ok(Value::Null)
        }
        _ => bail!("configuration"),
    }
}

// Neither GitHub response bodies nor request details should escape into logs/UI.
fn message(error: anyhow::Error) -> String {
    let code = error.to_string();
    match code.as_str() {
        "configuration" | "denied" | "expired" | "network" | "signIn" | "notFound" | "access"
        | "rate" | "changed" | "unsafeRepo" | "unlock" | "unsupportedFormat" | "password"
        | "size" | "sessionChanged" | "externalConflict" | "invalidLogin" | "loginTaken"
        | "tracking" | "keyring" | "storageBusy" => code,
        _ => "failed".into(),
    }
}

#[tauri::command]
pub async fn github_sync(
    service: State<'_, SyncService>,
    store: State<'_, Shared>,
    profile: Option<String>,
    action: Action,
) -> Result<Value, String> {
    let service = service.inner().clone();
    let store = store.inner().clone();
    tauri::async_runtime::spawn_blocking(move || execute(service, store, profile, action))
        .await
        .map_err(|_| "failed".to_owned())?
        .map_err(message)
}
