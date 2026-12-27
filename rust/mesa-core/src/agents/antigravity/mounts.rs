//! The old mesa-vault and mesa-decisions servers and allow rules in Antigravity's own files, which
//! install removes (mesa-mount.ts, ADR-0031).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::agents::antigravity::settings_path;
use crate::hooks::file::{Judged, Loaded, read, write};
use crate::shared::formats::js_json;

/// `antigravityMcpConfig`.
pub(crate) fn mcp_path(home: &Path) -> PathBuf {
    home.join(".gemini/config/mcp_config.json")
}

/// The servers Mesa mounted, by name and the subcommand each ran.
const SERVERS: [(&str, &str); 2] = [
    ("mesa-vault", "vault mcp"),
    ("mesa-decisions", "decisions mcp"),
];

fn rule_of(name: &str) -> String {
    format!("mcp({name}/*)")
}

/// mesa-mount.ts `owned`: a command and args ending in the server's subcommand, at most `disabled`.
fn mount_owned(entry: &Value, subcommand: &str) -> bool {
    let Some(entry) = entry.as_object() else {
        return false;
    };
    let args: Option<Vec<&str>> = entry
        .get("args")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().map(Value::as_str).collect());
    entry
        .keys()
        .all(|k| ["command", "args", "disabled"].contains(&k.as_str()))
        && entry.get("command").is_some_and(Value::is_string)
        && args.is_some_and(|a| a[a.len().saturating_sub(2)..].join(" ") == subcommand)
}

/// Both files read: Mesa's servers and rules, and whether any is left.
struct Mounts {
    mcp: Loaded,
    servers: Map<String, Value>,
    rules: Loaded,
    permissions: Map<String, Value>,
    allow: Vec<Value>,
    left: bool,
}

fn mine(rule: &Value) -> bool {
    SERVERS
        .iter()
        .any(|(name, _)| *rule == rule_of(name).as_str())
}

/// `readConfig`, its refusal as `Err` (`load` makes it the conflict).
fn read_mounts(home: &Path) -> Judged<Mounts> {
    let mcp_file = mcp_path(home);
    let mcp = match read(&mcp_file)? {
        Ok(loaded) => loaded,
        Err(message) => return Some(Err(message)),
    };
    let servers = match mcp.settings.get("mcpServers") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(servers)) => servers.clone(),
        Some(_) => {
            let m = format!(
                "{}: mcpServers is not an object; Mesa left it unchanged",
                mcp_file.display()
            );
            return Some(Err(m));
        }
    };
    for (name, subcommand) in SERVERS {
        if servers
            .get(name)
            .is_some_and(|e| !mount_owned(e, subcommand))
        {
            let m = format!(
                "{}: {name} belongs to another server; Mesa left it unchanged",
                mcp_file.display()
            );
            return Some(Err(m));
        }
    }
    let rules_file = settings_path(home);
    let rules = match read(&rules_file)? {
        Ok(loaded) => loaded,
        Err(message) => return Some(Err(message)),
    };
    let refused = format!(
        "{}: permissions.allow is not a list; Mesa left it unchanged",
        rules_file.display()
    );
    let permissions = match rules.settings.get("permissions") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(p)) => p.clone(),
        Some(_) => return Some(Err(refused)),
    };
    let allow = match permissions.get("allow") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a.clone(),
        Some(_) => return Some(Err(refused)),
    };
    let left = SERVERS.iter().any(|(n, _)| servers.contains_key(*n)) || allow.iter().any(mine);
    Some(Ok(Mounts {
        mcp,
        servers,
        rules,
        permissions,
        allow,
        left,
    }))
}

/// `mesaMountStatus`: `{path, rulePath, left}`, with the conflict that keeps Mesa out.
fn mount_status(home: &Path, read: &Result<Mounts, String>) -> Value {
    let mut status = json!({
        "path": mcp_path(home).to_str(),
        "rulePath": settings_path(home).to_str(),
        "left": read.as_ref().is_ok_and(|m| m.left),
    });
    if let Err(conflict) = read {
        status["conflict"] = json!(conflict);
    }
    status
}

pub fn mounts(home: &Path) -> Option<Value> {
    Some(mount_status(home, &read_mounts(home)?))
}

/// `save`: written, or removed when all it would hold is `empty`.
fn save(file: &Path, loaded: &Loaded, settings: &Map<String, Value>, empty: &str) -> Option<()> {
    if js_json::stringify(&Value::Object(settings.clone()), "") == empty {
        fs::remove_file(file).ok()
    } else {
        write(file, loaded, settings)
    }
}

/// `removeMesaMounts`: Mesa's entries and rules only; every other server, rule and setting stays.
pub fn remove_mounts(home: &Path) -> Option<Value> {
    let read = read_mounts(home)?;
    let Ok(m) = read
        .as_ref()
        .map_err(|_| ())
        .and_then(|m| if m.left { Ok(m) } else { Err(()) })
    else {
        let mut status = mount_status(home, &read);
        status["changed"] = json!(false);
        return Some(status);
    };
    let others: Map<String, Value> = m
        .servers
        .iter()
        .filter(|(n, _)| !SERVERS.iter().any(|(s, _)| s == n))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if others.len() != m.servers.len() {
        let mut next = m.mcp.settings.clone();
        next.insert("mcpServers".into(), Value::Object(others));
        save(&mcp_path(home), &m.mcp, &next, r#"{"mcpServers":{}}"#)?;
    }
    if m.allow.iter().any(mine) {
        let mut permissions = m.permissions.clone();
        let kept: Vec<Value> = m.allow.iter().filter(|r| !mine(r)).cloned().collect();
        permissions.insert("allow".into(), Value::Array(kept));
        let mut next = m.rules.settings.clone();
        next.insert("permissions".into(), Value::Object(permissions));
        save(
            &settings_path(home),
            &m.rules,
            &next,
            r#"{"permissions":{"allow":[]}}"#,
        )?;
    }
    let mut status = mounts(home)?;
    status["changed"] = json!(true);
    Some(status)
}
