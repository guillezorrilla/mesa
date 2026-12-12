//! Mesa's entries in the agents' hook files, read as core's status readers read them
//! (agents/hooks.ts `hooksStatus`, claude/hooks.ts, codex/hooks.ts, antigravity/hooks.ts and
//! mesa-mount.ts `mesaMountStatus`), for doctor. A file that does not read as JSON here, a shape core
//! would trip on, or Mesa's entries with no `self` to compare them to is `None`, for the original.

use std::path::Path;

use serde_json::{Map, Value};

const GUARD: &str = "[ -z \"$MESA_SESSION_ID\" ] || ";
/// SPEAKING_EVENTS: the events whose stdout reaches the agent.
const SPEAKING: [&str; 4] = ["SessionStart", "UserPromptSubmit", "Stop", "PreToolUse"];

/// One event Mesa hooks, and whether its entry runs async (claude/hooks.ts HOOK_EVENTS).
pub type Event = (&'static str, bool);

pub const CLAUDE_EVENTS: [Event; 10] = [
    ("SessionStart", false),
    ("UserPromptSubmit", false),
    ("PermissionRequest", false),
    ("PreToolUse", false),
    ("PostToolUse", true),
    ("Notification", true),
    ("SubagentStart", true),
    ("SubagentStop", true),
    ("Stop", false),
    ("SessionEnd", false),
];

pub const CODEX_EVENTS: [Event; 9] = [
    ("SessionStart", false),
    ("UserPromptSubmit", false),
    ("PermissionRequest", false),
    ("PostToolUse", false),
    ("Interrupt", false),
    ("SubagentStart", false),
    ("SubagentStop", false),
    ("Stop", false),
    ("SessionEnd", false),
];

/// `HookFileStatus`: each event's entry current, all of them, and Mesa's entries out of date.
pub struct FileStatus {
    pub installed: bool,
    pub stale: bool,
    pub events: Vec<bool>,
}

/// `shellWord` in lib/process.ts: one POSIX shell word, single-quoted.
pub fn shell_word(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

fn tail(agent: &str, event: Option<&str>) -> String {
    let continues = if event == Some("Stop") {
        " --continues"
    } else {
        ""
    };
    let output = if event.is_some_and(|e| SPEAKING.contains(&e)) {
        "2>/dev/null"
    } else {
        ">/dev/null 2>&1"
    };
    format!(" hook {agent}{continues} {output} || true")
}

/// `hookCommand`: the command line this mesa writes for one event.
fn hook_command(me: &[String], agent: &str, event: &str) -> String {
    let words: Vec<String> = me.iter().map(|w| shell_word(w)).collect();
    format!("{GUARD}{}{}", words.join(" "), tail(agent, Some(event)))
}

/// `read`: the file's settings object, empty when there is no file; `None` when it does not read.
pub fn read(path: &Path) -> Option<Map<String, Value>> {
    if !path.exists() {
        return Some(Map::new());
    }
    let text = String::from_utf8(std::fs::read(path).ok()?).ok()?;
    match serde_json::from_str(&text).ok()? {
        Value::Object(settings) => Some(settings),
        _ => None,
    }
}

/// `mesaHooks`: Mesa's entries for one event, each its command and `async`; `None` for a
/// shape core would throw on (or read differently), which this port leaves alone.
fn mesa_hooks<'a>(
    settings: &'a Map<String, Value>,
    event: &str,
    agent: &str,
) -> Option<Vec<(&'a str, Option<&'a Value>)>> {
    let groups = match settings.get("hooks") {
        None => return Some(Vec::new()),
        Some(Value::Object(hooks)) => match hooks.get(event) {
            None => return Some(Vec::new()),
            Some(Value::Array(groups)) => groups,
            Some(_) => return None,
        },
        Some(_) => return None,
    };
    let ends = [
        tail(agent, None),
        tail(agent, Some("SessionStart")),
        tail(agent, Some("Stop")),
    ];
    let mut found = Vec::new();
    for group in groups {
        let hooks = match group.as_object()?.get("hooks") {
            None | Some(Value::Null) => continue,
            Some(Value::Array(hooks)) => hooks,
            Some(_) => return None,
        };
        for hook in hooks {
            let hook = hook.as_object()?;
            let Some(command) = hook.get("command") else {
                continue;
            };
            let Some(command) = command.as_str() else {
                continue;
            };
            if command.starts_with(GUARD) && ends.iter().any(|e| command.ends_with(e.as_str())) {
                found.push((command, hook.get("async")));
            }
        }
    }
    Some(found)
}

/// `hooksStatus` of one agent's file: Mesa's entries compared with what this mesa (`me`) writes.
pub fn status(
    settings: &Map<String, Value>,
    agent: &str,
    events: &[Event],
    me: Option<&[String]>,
) -> Option<FileStatus> {
    let mut each = Vec::new();
    let (mut other, mut any) = (false, false);
    for (event, is_async) in events {
        let hooks = mesa_hooks(settings, event, agent)?;
        if hooks.is_empty() {
            each.push(false);
            continue;
        }
        any = true;
        let want = hook_command(me?, agent, event);
        let current = |(command, flag): &(&str, Option<&Value>)| {
            *command == want
                && match flag {
                    None => !is_async,
                    Some(Value::Bool(true)) => *is_async,
                    Some(_) => false,
                }
        };
        each.push(hooks.iter().any(current));
        other |= hooks.iter().any(|h| !current(h));
    }
    let installed = each.iter().all(|e| *e);
    Some(FileStatus {
        installed,
        stale: other || (!installed && any),
        events: each,
    })
}

const ANTIGRAVITY_HOOK: &str = "mesa-session-instructions";
const CREATED_FILE: &str = "Mesa created this hooks file";

/// Antigravity's `hooksStatus` (antigravity/hooks.ts): Mesa's one entry, by its name.
pub fn antigravity(path: &Path, me: Option<&[String]>) -> Option<(bool, bool)> {
    let settings = read(path)?;
    let Some(entry) = settings.get(ANTIGRAVITY_HOOK) else {
        return Some((false, false));
    };
    let fields = entry.as_object()?;
    let handlers = fields.get("PreInvocation")?.as_array()?;
    let handler = handlers.first()?.as_object()?;
    let command = handler.get("command")?.as_str()?;
    // `owned`; any other entry is core's conflict, which the original words.
    let owned = fields
        .keys()
        .all(|k| ["PreInvocation", "enabled", "description"].contains(&k.as_str()))
        && fields.get("enabled").is_none_or(Value::is_boolean)
        && fields.get("description").is_none_or(|d| d == CREATED_FILE)
        && handlers.len() == 1
        && handler.get("type").is_some_and(|t| t == "command")
        && handler.keys().all(|k| k == "type" || k == "command")
        && command.starts_with("[ -z \"$MESA_SESSION_ID\" ] && printf '{}' || ")
        && command.ends_with(" hook antigravity 2>/dev/null || printf '{}'");
    if !owned {
        return None;
    }
    let words: Vec<String> = me?.iter().map(|w| shell_word(w)).collect();
    let want = format!(
        "[ -z \"$MESA_SESSION_ID\" ] && printf '{{}}' || {} hook antigravity 2>/dev/null || printf '{{}}'",
        words.join(" ")
    );
    let installed = fields.get("enabled") != Some(&Value::Bool(false)) && command == want;
    Some((installed, !installed))
}

/// The servers Mesa once mounted in Antigravity, and the subcommand each ran (mesa-mount.ts).
const SERVERS: [(&str, &str); 2] = [
    ("mesa-vault", "vault mcp"),
    ("mesa-decisions", "decisions mcp"),
];

/// `mesaMountStatus`: whether Mesa's old entries or allow rules are left (`Ok`), or the conflict
/// that keeps Mesa out of the files (`Err`).
pub fn mounts(mcp_file: &Path, rules_file: &Path) -> Option<Result<bool, String>> {
    let mcp = read(mcp_file)?;
    let servers = match mcp.get("mcpServers") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(servers)) => servers.clone(),
        Some(_) => {
            let file = mcp_file.to_str()?;
            return Some(Err(format!(
                "{file}: mcpServers is not an object; Mesa left it unchanged"
            )));
        }
    };
    for (name, subcommand) in SERVERS {
        let Some(entry) = servers.get(name) else {
            continue;
        };
        let owned = entry.as_object().is_some_and(|e| {
            let args = e.get("args").and_then(Value::as_array);
            e.keys()
                .all(|k| ["command", "args", "disabled"].contains(&k.as_str()))
                && e.get("command").is_some_and(Value::is_string)
                && args.is_some_and(|a| {
                    let words: Option<Vec<&str>> = a.iter().map(Value::as_str).collect();
                    words.is_some_and(|w| w[w.len().saturating_sub(2)..].join(" ") == subcommand)
                })
        });
        if !owned {
            let file = mcp_file.to_str()?;
            return Some(Err(format!(
                "{file}: {name} belongs to another server; Mesa left it unchanged"
            )));
        }
    }
    let rules = read(rules_file)?;
    let allow = match rules.get("permissions") {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(Value::Object(p)) => match p.get("allow") {
            None | Some(Value::Null) => Some(Vec::new()),
            Some(Value::Array(allow)) => Some(allow.clone()),
            Some(_) => None,
        },
        Some(_) => None,
    };
    let Some(allow) = allow else {
        let file = rules_file.to_str()?;
        return Some(Err(format!(
            "{file}: permissions.allow is not a list; Mesa left it unchanged"
        )));
    };
    let left = SERVERS.iter().any(|(name, _)| servers.contains_key(*name))
        || allow.iter().any(|rule| {
            SERVERS
                .iter()
                .any(|(name, _)| rule.as_str() == Some(&format!("mcp({name}/*)")))
        });
    Some(Ok(left))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mesa_entries_are_compared_with_this_mesa() {
        let me = vec!["/bin/node".to_string(), "/a b/mesa.js".to_string()];
        let entry = |event: &str, is_async: bool| {
            let mut hook = json!({"type": "command", "command": hook_command(&me, "codex", event)});
            if is_async {
                hook["async"] = json!(true);
            }
            json!([{"hooks": [hook]}])
        };
        let mut hooks = Map::new();
        for (event, is_async) in CODEX_EVENTS {
            hooks.insert(event.into(), entry(event, is_async));
        }
        let settings = json!({"hooks": hooks})
            .as_object()
            .cloned()
            .unwrap_or_default();
        let ok = status(&settings, "codex", &CODEX_EVENTS, Some(&me));
        assert!(ok.is_some_and(|s| s.installed && !s.stale));
        // Mesa's entries with no self to compare them to are the original's.
        assert!(status(&settings, "codex", &CODEX_EVENTS, None).is_none());
        let none = status(&Map::new(), "codex", &CODEX_EVENTS, None);
        assert!(none.is_some_and(|s| !s.installed && !s.stale));
        assert_eq!(shell_word("it's"), "'it'\\''s'");
    }
}
