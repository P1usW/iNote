use super::*;
use github::{field, send};
use reqwest::blocking::Client;
use zeroize::Zeroizing;

// Public build settings. The webview never supplies the OAuth client.
#[derive(Clone, Copy)]
pub(super) struct Registration {
    pub client: &'static str,
    pub slug: &'static str,
}

impl Registration {
    pub fn new(client: Option<&'static str>, slug: Option<&'static str>) -> Option<Self> {
        let client = client?.trim();
        let slug = slug?.trim();
        if client.is_empty()
            || client.len() > 100
            || !client
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_'))
            || slug.is_empty()
            || slug.len() > 100
            || !slug.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        {
            return None;
        }

        Some(Self { client, slug })
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Credentials {
    pub client: String,
    pub login: String,
    pub owner: u64,
    pub repo: Option<u64>,
    pub key: Option<String>,
    pub access: String,
    refresh: Option<String>,
    pub(super) until: u64,
}

pub(super) struct Pending {
    client: String,
    code: String,
    interval: u64,
    pub(super) next: u64,
    expires: u64,
}

#[derive(Default)]
pub(super) struct Account {
    scope: String,
    pub credentials: Credentials,
    pub(super) pending: Option<Pending>,
    pub saved: bool,
    // A failed refresh write must not leave the old credentials behind on disconnect.
    stored: bool,
    pub loaded: bool,
}

impl Account {
    pub fn new(directory: &std::path::Path) -> Self {
        use ring::digest::{digest, SHA256};

        let scope = B64.encode(digest(&SHA256, directory.as_os_str().as_encoded_bytes()));
        Self {
            scope,
            ..Self::default()
        }
    }

    fn entry(&self) -> Result<keyring::Entry> {
        Ok(keyring::Entry::new("iNote GitHub Sync", &self.scope)?)
    }

    pub fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        if let Ok(value) = self.entry().and_then(|e| Ok(e.get_password()?)) {
            let bytes = Zeroizing::new(value);
            if let Ok(data) = serde_json::from_str(&bytes) {
                self.credentials = data;
                self.saved = true;
                self.stored = true;
            }
        }
    }

    pub fn persist(&mut self) {
        self.saved = self.save().is_ok();
        self.stored |= self.saved;
    }

    fn save(&self) -> Result<()> {
        let bytes = Zeroizing::new(serde_json::to_string(&self.credentials)?);
        self.entry()?.set_password(&bytes)?;
        Ok(())
    }

    pub fn disconnect(&mut self) -> Result<()> {
        if self.stored {
            match self.entry()?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => (),
                Err(_) => bail!("keyring"),
            }
        }
        *self = Self {
            scope: std::mem::take(&mut self.scope),
            loaded: true,
            ..Self::default()
        };
        Ok(())
    }

    pub fn begin(&mut self, http: &Client, app: Registration) -> Result<Value> {
        let body = send(
            http.post("https://github.com/login/device/code")
                .header("Accept", "application/json")
                .form(&[("client_id", app.client)]),
        )?;
        ensure!(body.get("error").is_none(), "configuration");
        let interval = body["interval"].as_u64().unwrap_or(5).clamp(5, 60);
        let ttl = body["expires_in"].as_u64().unwrap_or(900).min(1800);
        let user_code = field(&body, "user_code")?;
        self.pending = Some(Pending {
            client: app.client.into(),
            code: field(&body, "device_code")?.into(),
            interval,
            next: now() + interval,
            expires: now() + ttl,
        });
        Ok(json!({"code":user_code,"interval":interval}))
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    pub fn poll(&mut self, http: &Client) -> Result<Value> {
        let p = self.pending.as_mut().ok_or_else(|| anyhow!("expired"))?;
        ensure!(now() < p.expires, "expired");
        if now() < p.next {
            return Ok(json!({"interval":p.interval}));
        }
        let body = token(
            http,
            &[
                ("client_id", &p.client),
                ("device_code", &p.code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ],
        )?;
        match body["error"].as_str() {
            Some("slow_down") => p.interval += 5,
            Some("authorization_pending") => (),
            Some("access_denied") => bail!("denied"),
            Some(_) => bail!("expired"),
            None => {
                let mut credentials = Credentials {
                    client: p.client.clone(),
                    ..Credentials::default()
                };
                credentials.update(&body)?;
                let user = send(
                    http.get("https://api.github.com/user")
                        .bearer_auth(&credentials.access),
                )?;
                credentials.login = field(&user, "login")?.into();
                credentials.owner = user["id"].as_u64().ok_or_else(|| anyhow!("network"))?;
                if self.credentials.owner == credentials.owner {
                    credentials.repo = self.credentials.repo;
                    credentials.key = self.credentials.key.take();
                }
                self.credentials = credentials;
                self.pending = None;
                self.persist();
                return Ok(json!({"connected":true}));
            }
        }
        p.next = now() + p.interval;
        Ok(json!({"interval":p.interval}))
    }

    pub fn refresh(&mut self, http: &Client) -> Result<()> {
        let c = &mut self.credentials;
        ensure!(!c.access.is_empty(), "signIn");
        if c.until > now() + 90 {
            return Ok(());
        }
        let refresh = c.refresh.as_deref().ok_or_else(|| anyhow!("signIn"))?;
        let body = token(
            http,
            &[
                ("client_id", &c.client),
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh),
            ],
        )?;
        c.update(&body)?;
        self.persist();
        Ok(())
    }
}

fn token(client: &Client, params: &[(&str, &str)]) -> Result<Value> {
    send(
        client
            .post("https://github.com/login/oauth/access_token")
            .header("Accept", "application/json")
            .form(params),
    )
}

impl Credentials {
    fn update(&mut self, body: &Value) -> Result<()> {
        ensure!(body.get("error").is_none(), "signIn");
        self.access = field(body, "access_token")?.into();
        self.until = body["expires_in"]
            .as_u64()
            .map(|ttl| now().saturating_add(ttl))
            .unwrap_or(u64::MAX);
        self.refresh = body["refresh_token"].as_str().map(String::from);
        Ok(())
    }
}
