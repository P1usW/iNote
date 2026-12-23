use super::*;
use std::io::Write;
use toml_edit::{DocumentMut, Item, Table};

pub(super) fn path(client: &str) -> Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| anyhow::anyhow!("clientConfig"))?;
    Ok(match client {
        "codex" => std::env::var_os("CODEX_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".codex"))
            .join("config.toml"),
        "claudeCode" => std::env::var_os("CLAUDE_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or(home)
            .join(".claude.json"),
        "claudeDesktop" => dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("clientConfig"))?
            .join("Claude/claude_desktop_config.json"),
        _ => bail!("clientConfig"),
    })
}

pub(super) fn command() -> Result<(PathBuf, Vec<String>)> {
    #[cfg(target_os = "linux")]
    if let Some(app) = std::env::var_os("APPIMAGE") {
        return Ok((app.into(), vec!["--mcp".into()]));
    }
    let exe = std::env::current_exe()?
        .with_file_name(format!("inote-mcp{}", std::env::consts::EXE_SUFFIX));
    Ok((exe, vec![]))
}

pub(super) fn entry(id: &str, token: &str) -> Result<Value> {
    let (exe, mut args) = command()?;
    args.extend(["--connection".into(), id.to_owned()]);
    Ok(json!({"command":exe,"args":args,"env":{"INOTE_MCP_TOKEN":token}}))
}

// Refuse to take over an entry that another program or the user has replaced.
fn owner(token: Option<&str>, old: Option<&str>) -> Result<()> {
    ensure!(
        old.is_some() && token.map(hash).as_deref() == old,
        "clientConflict"
    );
    Ok(())
}

pub(super) fn merge(
    client: &str,
    source: &str,
    id: &str,
    old: Option<&str>,
    new: Option<&Value>,
) -> Result<String> {
    let key = format!("inote-{id}");
    if client == "codex" {
        let mut doc = source
            .parse::<DocumentMut>()
            .map_err(|_| anyhow::anyhow!("clientConfig"))?;
        let servers = doc
            .entry("mcp_servers")
            .or_insert_with(|| {
                let mut servers = Table::new();
                // A manual snippet can be appended even if [mcp_servers] is already present.
                servers.set_implicit(true);
                Item::Table(servers)
            })
            .as_table_like_mut()
            .ok_or_else(|| anyhow::anyhow!("clientConfig"))?;
        if let Some(existing) = servers.get(&key) {
            owner(
                existing
                    .get("env")
                    .and_then(|e| e.get("INOTE_MCP_TOKEN"))
                    .and_then(Item::as_str),
                old,
            )?;
        }
        if let Some(value) = new {
            let mut item = Table::new();
            item["command"] = toml_edit::value(value["command"].as_str().unwrap());
            let mut args = toml_edit::Array::new();
            for arg in value["args"].as_array().unwrap() {
                args.push(arg.as_str().unwrap());
            }
            item["args"] = toml_edit::value(args);
            let mut env = toml_edit::InlineTable::new();
            env.insert(
                "INOTE_MCP_TOKEN",
                value["env"]["INOTE_MCP_TOKEN"].as_str().unwrap().into(),
            );
            item["env"] = toml_edit::value(env);
            servers.insert(&key, Item::Table(item));
        } else {
            servers.remove(&key);
        }
        return Ok(doc.to_string());
    }
    let mut doc: Value = serde_json::from_str(if source.is_empty() { "{}" } else { source })
        .map_err(|_| anyhow::anyhow!("clientConfig"))?;
    let servers = doc
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("clientConfig"))?
        .entry("mcpServers")
        .or_insert(json!({}))
        .as_object_mut()
        .ok_or_else(|| anyhow::anyhow!("clientConfig"))?;
    if let Some(existing) = servers.get(&key) {
        owner(existing["env"]["INOTE_MCP_TOKEN"].as_str(), old)?;
    }
    if let Some(value) = new {
        servers.insert(key, value.clone());
    } else {
        servers.remove(&key);
    }
    Ok(serde_json::to_string_pretty(&doc)?)
}

pub(super) fn install(
    path: &Path,
    client: &str,
    id: &str,
    old: Option<&str>,
    new: Option<&Value>,
) -> Result<()> {
    ensure!(path.is_absolute(), "clientConfig");
    let dir = path.parent().unwrap();
    if new.is_none() && !path.try_exists()? {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    files::checked(dir)?;
    let source = if path.try_exists()? {
        files::checked(path)?;
        Some(fs::read_to_string(path)?)
    } else {
        None
    };
    let text = merge(client, source.as_deref().unwrap_or_default(), id, old, new)?;
    let mut next = tempfile::NamedTempFile::new_in(dir)?;
    next.write_all(text.as_bytes())?;
    next.as_file().sync_all()?;

    if let Some(previous) = source {
        // An existing private client configuration must never be treated as a fresh empty file.
        ensure!(
            !previous.trim().is_empty() || client == "codex",
            "clientConfig"
        );
        let mut backup = tempfile::NamedTempFile::new_in(dir)?;
        backup.write_all(previous.as_bytes())?;
        backup.as_file().sync_all()?;
        backup.persist(dir.join(format!(".inote-{client}.bak")))?;
        ensure!(fs::read_to_string(path)? == previous, "clientConflict");
        next.persist(path)?;
    } else {
        next.persist_noclobber(path)?;
    }
    Ok(())
}
