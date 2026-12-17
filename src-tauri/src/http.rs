use crate::Shared;
use base64::{prelude::BASE64_STANDARD, Engine};
use reqwest::{
    multipart::{Form, Part},
    Client, Method, Url,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::State;
use tokio::sync::oneshot;

#[derive(Default)]
pub struct Pending(Mutex<HashMap<(String, String), oneshot::Sender<()>>>);

#[derive(Deserialize)]
pub struct Request {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: String,
    multipart: Option<Vec<Field>>,
    timeout: u64,
}

#[derive(Deserialize)]
struct Field {
    name: String,
    value: String,
    file: Option<String>,
}

fn sensitive(name: &str) -> bool {
    let name = name.to_ascii_lowercase();

    [
        "auth",
        "cookie",
        "password",
        "secret",
        "token",
        "apikey",
        "api_key",
        "api-key",
        "signature",
    ]
    .iter()
    .any(|s| name.contains(s))
        || name == "key"
}

fn reference(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

fn placeholder(value: &str) -> bool {
    value
        .strip_prefix("{{")
        .and_then(|s| s.strip_suffix("}}"))
        .is_some_and(|s| reference(s.trim()))
}

fn contains_credentials(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.iter().any(|(name, v)| {
            (sensitive(name) && v.as_str().is_some_and(|s| !s.is_empty() && !placeholder(s)))
                || contains_credentials(v)
        }),
        Value::Array(values) => values.iter().any(contains_credentials),
        _ => false,
    }
}

pub fn valid_template(row: &Value) -> bool {
    let Some(obj) = row.as_object() else {
        return false;
    };
    let allowed = [
        "id", "parent", "name", "url", "method", "headers", "params", "mode", "body", "fields",
        "timeout", "auth", "keyName", "authRef", "userRef",
    ];
    if obj.keys().any(|k| !allowed.contains(&k.as_str()))
        || row["name"].as_str().is_none_or(|s| s.trim().is_empty())
    {
        return false;
    }
    for k in ["authRef", "userRef"] {
        if obj
            .get(k)
            .is_some_and(|v| v.as_str().is_none_or(|s| !s.is_empty() && !reference(s)))
        {
            return false;
        }
    }

    let url = row["url"].as_str().unwrap_or("");
    if let Ok(parsed) = Url::parse(url) {
        if parsed.password().is_some() || !parsed.username().is_empty() {
            return false;
        }
    }
    if let Some((_, query)) = url.split_once('?') {
        if reqwest::Url::parse(&format!("https://example.invalid/?{query}")).is_ok_and(|parsed| {
            parsed
                .query_pairs()
                .any(|(k, v)| sensitive(&k) && !placeholder(&v))
        }) {
            return false;
        }
    }
    if let Some(body) = row["body"].as_str() {
        if serde_json::from_str::<Value>(body).is_ok_and(|v| contains_credentials(&v)) {
            return false;
        }
    }
    for k in ["headers", "fields", "params"] {
        let Some(pairs) = row[k].as_array() else {
            return false;
        };
        for pair in pairs {
            let name = pair["name"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if !pair.as_object().is_some_and(|p| {
                p.keys()
                    .all(|k| matches!(k.as_str(), "name" | "value" | "enabled" | "secret"))
            }) || pair["secret"] != false
                || sensitive(&name)
            {
                return false;
            }
        }
    }
    true
}

fn failure(e: reqwest::Error) -> String {
    if e.is_timeout() {
        "timeout"
    } else if e.is_builder() {
        "invalid"
    } else {
        "network"
    }
    .into()
}

async fn execute(req: Request) -> Result<Value, String> {
    let method = Method::from_bytes(req.method.as_bytes()).map_err(|_| "invalid")?;
    let url = Url::parse(&req.url).map_err(|_| "invalid")?;

    if !matches!(
        method.as_str(),
        "GET" | "HEAD" | "POST" | "PUT" | "DELETE" | "PATCH" | "OPTIONS"
    ) || !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || !(1..=600).contains(&req.timeout)
    {
        return Err("invalid".into());
    }

    let client = Client::builder()
        .timeout(Duration::from_secs(req.timeout))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(failure)?;
    let mut builder = client.request(method, url);

    for (name, value) in req.headers {
        builder = builder.header(name, value);
    }

    if let Some(fields) = req.multipart {
        let mut form = Form::new();

        for field in fields {
            form = if let Some(name) = field.file {
                let data = BASE64_STANDARD.decode(field.value).map_err(|_| "invalid")?;
                form.part(field.name, Part::bytes(data).file_name(name))
            } else {
                form.text(field.name, field.value)
            };
        }

        builder = builder.multipart(form);
    } else if !req.body.is_empty() {
        builder = builder.body(req.body);
    }

    let start = Instant::now();
    let mut response = builder.send().await.map_err(failure)?;
    let status = response.status().to_string();
    let headers = response
        .headers()
        .iter()
        .map(|(k, v)| format!("{}: {}", k.as_str(), v.to_str().unwrap_or("…")))
        .collect::<Vec<_>>()
        .join("\n");
    let mut body = Vec::new();

    while let Some(chunk) = response.chunk().await.map_err(failure)? {
        if body.len() + chunk.len() > 10 * 1024 * 1024 {
            return Err("tooLarge".into());
        }
        body.extend_from_slice(&chunk);
    }

    Ok(json!({
        "status":status,
        "headers":headers,
        "body":String::from_utf8_lossy(&body),
        "size":body.len(),
        "elapsed":start.elapsed().as_millis()
    }))
}

fn check(store: &Shared, profile: &str) -> Result<(), String> {
    let locked = store.lock().map_err(|_| "storage")?;

    if locked.active_profile().ok() != Some(profile) {
        return Err("sessionChanged".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn send_http(
    store: State<'_, Shared>,
    pending: State<'_, Pending>,
    profile: String,
    id: String,
    request: Request,
) -> Result<Value, String> {
    check(&store, &profile)?;
    let key = (profile.clone(), id);
    let (tx, rx) = oneshot::channel();
    pending
        .0
        .lock()
        .map_err(|_| "storage")?
        .insert(key.clone(), tx);

    let result = execute_or_cancel(request, rx).await;

    pending.0.lock().map_err(|_| "storage")?.remove(&key);
    check(&store, &profile)?;
    result
}

#[tauri::command]
pub fn cancel_http(pending: State<'_, Pending>, profile: String, id: String) {
    if let Ok(mut requests) = pending.0.lock() {
        requests.remove(&(profile, id));
    }
}

async fn execute_or_cancel(req: Request, rx: oneshot::Receiver<()>) -> Result<Value, String> {
    tokio::select! {
        _ = rx => Err("cancelled".into()),
        result = execute(req) => result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    fn local(delay: u64, bytes: usize) -> Request {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/echo", listener.local_addr().unwrap());
        thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut input = [0; 512];
            let _ = socket.read(&mut input);
            thread::sleep(Duration::from_millis(delay));
            let _ = write!(
                socket,
                "HTTP/1.1 201 Created\r\nContent-Length: {bytes}\r\nX-Test: hello\r\n\r\n"
            );
            let _ = socket.write_all(&vec![b'a'; bytes]);
        });
        Request {
            method: "POST".into(),
            url,
            headers: vec![],
            body: "hello".into(),
            multipart: None,
            timeout: 1,
        }
    }

    #[tokio::test]
    async fn local_http_response_and_limits() {
        let data = execute(local(0, 3)).await.unwrap();
        assert_eq!(data["body"], "aaa");
        assert_eq!(data["size"], 3);
        assert_eq!(data["status"], "201 Created");
        assert!(data["headers"].as_str().unwrap().contains("x-test: hello"));

        let mut big = local(0, 10 * 1024 * 1024 + 1);
        big.timeout = 10;
        assert_eq!(execute(big).await.unwrap_err(), "tooLarge");
        assert_eq!(execute(local(1400, 0)).await.unwrap_err(), "timeout");
        let (tx, rx) = oneshot::channel();
        let req = local(500, 1);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            drop(tx)
        });
        assert_eq!(execute_or_cancel(req, rx).await.unwrap_err(), "cancelled");
    }

    #[test]
    fn templates_do_not_include_credentials() {
        let mut row = json!({"name":"Example","headers":[],"params":[],"fields":[],"url":"{{baseUrl}}/users?token={{token}}","authRef":"api_token","body":r#"{"password":"{{password}}"}"#});
        assert!(valid_template(&row));
        row["body"] = json!(r#"{"account":{"password":"literal"}}"#);
        assert!(!valid_template(&row));
        row["body"] = json!("");
        row["url"] = json!("https://example.invalid?api_key=literal");
        assert!(!valid_template(&row));
        row["url"] = json!("https://alice:secret@example.invalid");
        assert!(!valid_template(&row));
    }
}
