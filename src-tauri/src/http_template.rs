use serde_json::Value;
use url::Url;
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
        if Url::parse(&format!("https://example.invalid/?{query}")).is_ok_and(|parsed| {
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
