//! Antigravity's global files as core's agents/antigravity reads and writes them: Mesa's
//! hooks in `hooks.json` (hooks.ts), and the old mesa-vault and mesa-decisions entries
//! and allow rules that install removes (mesa-mount.ts, ADR-0031).

pub mod acp;
pub(crate) mod lines;
mod questions;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::hooks::file::{Judged, Loaded, read, write};
use crate::shared::formats::js_json;
use crate::shared::process::shell_word;

/// The events Mesa hears of; a tool's take a matcher and a list, the others are the list.
const EVENTS: [&str; 3] = ["PreInvocation", "PostToolUse", "Stop"];
const NAME: &str = "mesa-session-instructions";
const CREATED_FILE: &str = "Mesa created this hooks file";
const HEAD: &str = "[ -z \"$MESA_SESSION_ID\" ] && printf '{}' || ";
const END: &str = " hook antigravity 2>/dev/null || printf '{}'";

/// `antigravityHooks`, `antigravityMcpConfig` and `antigravityCliSettings`.
pub fn hooks_path(home: &Path) -> PathBuf {
    home.join(".gemini/config/hooks.json")
}
fn mcp_path(home: &Path) -> PathBuf {
    home.join(".gemini/config/mcp_config.json")
}
pub(crate) fn settings_path(home: &Path) -> PathBuf {
    home.join(".gemini/antigravity-cli/settings.json")
}

/// `hookCommand`: inert outside a Mesa window, always valid hook JSON.
fn hook_command(me: &[String]) -> String {
    let words: Vec<String> = me.iter().map(|w| shell_word(w)).collect();
    format!("{HEAD}{}{END}", words.join(" "))
}

/// What Mesa's entry has for `event`, running `command`.
fn handlers(event: &str, command: &str) -> Value {
    let handler = json!([{"type": "command", "command": command}]);
    match event {
        "PostToolUse" => json!([{"matcher": "*", "hooks": handler}]),
        _ => handler,
    }
}

/// The command `event` runs in `entry`.
fn command_of<'a>(entry: &'a Value, event: &str) -> Option<&'a str> {
    let first = &entry[event][0];
    let handler = match event {
        "PostToolUse" => &first["hooks"][0],
        _ => first,
    };
    handler["command"].as_str()
}

/// `owned`: an entry only Mesa writes, with all of its events or the one it had before 1.6.
fn owned(entry: &Value) -> bool {
    let Some(fields) = entry.as_object() else {
        return false;
    };
    let mut events = fields.iter().filter(|(k, _)| EVENTS.contains(&k.as_str()));
    fields.contains_key("PreInvocation")
        && fields.keys().all(|k| {
            EVENTS.contains(&k.as_str()) || ["enabled", "description"].contains(&k.as_str())
        })
        && fields.get("enabled").is_none_or(Value::is_boolean)
        && fields.get("description").is_none_or(|d| d == CREATED_FILE)
        && events.all(|(event, held)| {
            command_of(entry, event).is_some_and(|c| {
                c.starts_with(HEAD) && c.ends_with(END) && *held == handlers(event, c)
            })
        })
}

/// `config`: the file, and Mesa's entry, refused when another hook holds its name.
fn config(home: &Path) -> Judged<Loaded> {
    let file = hooks_path(home);
    let loaded = match read(&file)? {
        Ok(loaded) => loaded,
        Err(message) => return Some(Err(message)),
    };
    if loaded.settings.get(NAME).is_some_and(|e| !owned(e)) {
        let message = format!(
            "{}: {NAME} belongs to another hook; Mesa left it unchanged",
            file.display()
        );
        return Some(Err(message));
    }
    Some(Ok(loaded))
}

/// `hooksStatus` of the settings read.
fn status_of(home: &Path, settings: &Map<String, Value>, me: &[String]) -> Value {
    let entry = settings.get(NAME);
    let command = hook_command(me);
    let on = |event: &str| {
        entry.is_some_and(|e| {
            e.get("enabled") != Some(&json!(false)) && command_of(e, event) == Some(&command)
        })
    };
    let installed = EVENTS.iter().all(|event| on(event));
    let events: Map<String, Value> = EVENTS
        .iter()
        .map(|event| ((*event).to_owned(), json!(on(event))))
        .collect();
    json!({
        "path": hooks_path(home).to_str(),
        "installed": installed,
        "stale": entry.is_some() && !installed,
        "events": events,
    })
}

pub fn status(home: &Path, me: &[String]) -> Judged<Value> {
    Some(config(home)?.map(|loaded| status_of(home, &loaded.settings, me)))
}

fn with_changed(mut status: Value, changed: bool) -> Value {
    status["changed"] = json!(changed);
    status
}

/// `installHooks`: Mesa's entry, keeping where it sat.
pub fn install(home: &Path, me: &[String]) -> Judged<Value> {
    let loaded = match config(home)? {
        Ok(loaded) => loaded,
        Err(message) => return Some(Err(message)),
    };
    let now = status_of(home, &loaded.settings, me);
    if now["installed"] == true {
        return Some(Ok(with_changed(now, false)));
    }
    let file = hooks_path(home);
    let mut entry = Map::new();
    let created = loaded.settings.get(NAME).and_then(|e| e.get("description"));
    if created == Some(&json!(CREATED_FILE)) || !file.exists() {
        entry.insert("description".into(), json!(CREATED_FILE));
    }
    for event in EVENTS {
        entry.insert(event.into(), handlers(event, &hook_command(me)));
    }
    let mut next = loaded.settings.clone();
    next.insert(NAME.into(), Value::Object(entry));
    write(&file, &loaded, &next)?;
    Some(Ok(with_changed(status_of(home, &next, me), true)))
}

/// `uninstallHooks`: Mesa's entry gone; a file Mesa created and nothing else holds goes too.
pub fn uninstall(home: &Path, me: &[String]) -> Judged<Value> {
    let loaded = match config(home)? {
        Ok(loaded) => loaded,
        Err(message) => return Some(Err(message)),
    };
    let Some(entry) = loaded.settings.get(NAME) else {
        return Some(Ok(with_changed(
            status_of(home, &loaded.settings, me),
            false,
        )));
    };
    let file = hooks_path(home);
    let mut rest = loaded.settings.clone();
    rest.shift_remove(NAME);
    if entry.get("description") == Some(&json!(CREATED_FILE)) && rest.is_empty() {
        fs::remove_file(&file).ok()?;
    } else {
        write(&file, &loaded, &rest)?;
    }
    Some(Ok(with_changed(status_of(home, &rest, me), true)))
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
