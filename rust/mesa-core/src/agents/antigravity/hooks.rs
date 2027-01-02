//! Mesa's hooks in Antigravity's `hooks.json` (hooks.ts): their state, and putting them there and
//! out.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::hooks::file::{Judged, Loaded, read, write};
use crate::shared::process::shell_word;

/// The events Mesa hears of; a tool's take a matcher and a list, the others are the list.
const EVENTS: [&str; 3] = ["PreInvocation", "PostToolUse", "Stop"];

const NAME: &str = "mesa-session-instructions";
const CREATED_FILE: &str = "Mesa created this hooks file";
const HEAD: &str = "[ -z \"$MESA_SESSION_ID\" ] && printf '{}' || ";
const END: &str = " hook antigravity 2>/dev/null || printf '{}'";

/// `antigravityHooks`.
pub fn hooks_path(home: &Path) -> PathBuf {
    home.join(".gemini/config/hooks.json")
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

/// Mesa's entry, each event running this mesa.
fn events(me: &[String]) -> impl Iterator<Item = (String, Value)> {
    let command = hook_command(me);
    EVENTS
        .into_iter()
        .map(move |event| (event.to_owned(), handlers(event, &command)))
}

/// All the hooks of a session whose bot only reads: Mesa's own, and its check of each tool
/// (bots/advisor/only_reads.rs), which refuses when it cannot run.
pub(super) fn only_reads(me: &[String]) -> Map<String, Value> {
    let words: Vec<String> = me.iter().map(|w| shell_word(w)).collect();
    let check = format!(
        r#"{} hook plan-guard 2>/dev/null || printf '{{"decision":"deny"}}'"#,
        words.join(" ")
    );
    let check = json!([{"matcher": ".*", "hooks": [{"type": "command", "command": check}]}]);
    Map::from_iter([
        (NAME.to_owned(), Value::Object(events(me).collect())),
        ("mesa-only-reads".to_owned(), json!({"PreToolUse": check})),
    ])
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
    entry.extend(events(me));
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
