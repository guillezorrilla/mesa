//! The JSON hook format Claude Code and Codex read, as core's agents/hooks.ts reads and writes it:
//! Mesa's entries told from the user's by their guard and tail, one per event, written in the
//! file's own indent through a symlink to its target. A settings file whose `hooks` JavaScript
//! would read in another shape (a `null` group, a string where a list goes) is `None`, for the
//! original; core's own refusals are `Err` with their invalid_config message.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::shared::formats::js_json;
use crate::shared::process::shell_word;

/// agents/hooks-update.ts `HOOKS_UPDATE_HINT`.
pub const HOOKS_UPDATE_HINT: &str = "needs an update: run `mesa hooks install`";

/// `SESSION_ID_VAR`'s guard: outside a Mesa session the hook is a no-op in the shell itself.
const GUARD: &str = "[ -z \"$MESA_SESSION_ID\" ] || ";
/// `SPEAKING_EVENTS`: the events whose stdout reaches the agent's context.
const SPEAKING: [&str; 5] = [
    "SessionStart",
    "UserPromptSubmit",
    "Stop",
    "PreToolUse",
    "PostToolUse",
];

/// One event Mesa hooks: its name, its matcher, and whether it runs async (`HookFile.events`).
pub type Event = (&'static str, Option<&'static str>, bool);

/// One agent's hook file (`HookFile`).
pub struct HookFile {
    pub path: PathBuf,
    pub agent: &'static str,
    pub events: &'static [Event],
}

/// A file as `read` found it: its settings, whether it ended in a newline, its indent, and
/// whether JSON.stringify would write its values back as this port does (shared/formats/js_json.rs `plain`).
pub struct Loaded {
    pub settings: Map<String, Value>,
    newline: bool,
    indent: String,
    plain: bool,
}

/// An answer, core's invalid_config message, or `None` for the original.
pub type Judged<T> = Option<Result<T, String>>;

/// `tail`: what follows the mesa words of one event's command.
fn tail(agent: &str, event: Option<&str>) -> String {
    let continues = if matches!(event, Some("Stop" | "PostToolUse" | "UserPromptSubmit")) {
        " --continues"
    } else {
        ""
    };
    let quiet = if event.is_some_and(|e| SPEAKING.contains(&e)) {
        "2>/dev/null"
    } else {
        ">/dev/null 2>&1"
    };
    format!(" hook {agent}{continues} {quiet} || true")
}

/// `hookCommand`: the guard, this mesa's words, and the event's tail.
pub fn hook_command(me: &[String], agent: &str, event: &str) -> String {
    let words: Vec<String> = me.iter().map(|w| shell_word(w)).collect();
    format!("{GUARD}{}{}", words.join(" "), tail(agent, Some(event)))
}

/// `isMesaHook`: exactly Mesa's guard and one of its tails, whatever mesa path sits between.
fn is_mesa_hook(hook: &Map<String, Value>, agent: &str) -> bool {
    hook.get("command")
        .and_then(Value::as_str)
        .is_some_and(|c| {
            c.starts_with(GUARD)
                && [None, Some("SessionStart"), Some("Stop")]
                    .iter()
                    .any(|e| c.ends_with(&tail(agent, *e)))
        })
}

/// Before --continues, Mesa's UserPromptSubmit already returned Faro advice. Only accept an
/// unflagged prompt when the installed command is the old synchronous, stdout-preserving one.
pub(super) fn legacy_prompt(home: &Path, agent: &str) -> bool {
    let file = match agent {
        "claude" => super::install::claude(home),
        "codex" => super::codex::file(&super::codex::home(home)),
        _ => return false,
    };
    let Some(Ok(loaded)) = load(&file.path) else {
        return false;
    };
    let hooks = mesa_hooks(&loaded.settings, "UserPromptSubmit", agent);
    matches!(hooks.as_slice(), [hook] if !hook.contains_key("async")
        && hook["command"].as_str().is_some_and(|s| s.ends_with(&tail(agent, Some("SessionStart")))))
}

/// `read`: no file, or one of only whitespace, is empty settings in two spaces; a file that is not a
/// JSON object is refused.
pub fn read(path: &Path) -> Judged<Loaded> {
    let blank = || fs::read(path).is_ok_and(|bytes| bytes.iter().all(u8::is_ascii_whitespace));
    if !path.exists() || blank() {
        let indent = "  ".to_owned();
        return Some(Ok(Loaded {
            settings: Map::new(),
            newline: true,
            indent,
            plain: true,
        }));
    }
    let text = String::from_utf8(fs::read(path).ok()?).ok()?;
    let indent = js_json::indent_of(&text).unwrap_or("  ").to_owned();
    // JSON.parse throwing is the same refusal as a value that is not an object.
    let value = crate::shared::formats::js_json::parse(&text)?.unwrap_or(Value::Null);
    let plain = js_json::plain(&value);
    Some(match value {
        Value::Object(settings) => Ok(Loaded {
            settings,
            newline: text.ends_with('\n'),
            indent,
            plain,
        }),
        _ => Err(format!(
            "{}: not valid JSON; fix it before Mesa edits it",
            path.display()
        )),
    })
}

/// `write`: in the file's own indent, through a symlink to its target, keeping its mode. A file
/// whose values JavaScript would write back otherwise is the original's.
pub fn write(path: &Path, loaded: &Loaded, settings: &Map<String, Value>) -> Option<()> {
    loaded.plain.then_some(())?;
    fs::create_dir_all(path.parent()?).ok()?;
    let target = if path.exists() {
        fs::canonicalize(path).ok()?
    } else {
        path.to_path_buf()
    };
    let mode = match fs::metadata(&target) {
        Ok(meta) => meta.permissions().mode() & 0o777,
        Err(_) => 0o600,
    };
    let value = Value::Object(settings.clone());
    let mut text = js_json::stringify(&value, &loaded.indent);
    if loaded.newline {
        text.push('\n');
    }
    crate::shared::state::write_atomic(&target, text.as_bytes(), mode)
}

/// Whether `hooks` has the shape core reads without a TypeError: events of lists of group
/// objects, each group's `hooks` absent or a list of objects.
fn shaped(settings: &Map<String, Value>) -> bool {
    let Some(hooks) = settings.get("hooks") else {
        return true;
    };
    hooks.as_object().is_some_and(|events| {
        events.values().all(|groups| {
            groups.as_array().is_some_and(|groups| {
                groups.iter().all(|g| {
                    g.as_object().is_some_and(|g| match g.get("hooks") {
                        None => true,
                        Some(list) => list
                            .as_array()
                            .is_some_and(|l| l.iter().all(Value::is_object)),
                    })
                })
            })
        })
    })
}

/// The file read and its shape checked.
pub fn load(path: &Path) -> Judged<Loaded> {
    let loaded = read(path)?;
    if let Ok(l) = &loaded {
        shaped(&l.settings).then_some(())?;
    }
    Some(loaded)
}

fn groups<'v>(settings: &'v Map<String, Value>, event: &str) -> &'v [Value] {
    settings
        .get("hooks")
        .and_then(|h| h.get(event))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn group_hooks(group: &Value) -> &[Value] {
    group
        .get("hooks")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// `mesaHooks`: Mesa's entries for one event, in every group.
fn mesa_hooks<'v>(
    settings: &'v Map<String, Value>,
    event: &str,
    agent: &str,
) -> Vec<&'v Map<String, Value>> {
    groups(settings, event)
        .iter()
        .flat_map(group_hooks)
        .filter_map(Value::as_object)
        .filter(|h| is_mesa_hook(h, agent))
        .collect()
}

/// `mesaEntry`: the entry this mesa writes for one event.
fn entry(me: &[String], agent: &str, (event, _, background): &Event) -> Value {
    let mut hook = json!({"type": "command", "command": hook_command(me, agent, event)});
    if *background {
        hook["async"] = json!(true);
    }
    hook
}

/// `isCurrent`: the same command, and `async` true exactly when the entry's is.
fn is_current(hook: &Map<String, Value>, want: &Value) -> bool {
    hook.get("command") == want.get("command") && hook.get("async") == want.get("async")
}

/// `hooksStatus` of settings already read: `{path, installed, stale, events}`.
pub fn status_of(file: &HookFile, settings: &Map<String, Value>, me: &[String]) -> Value {
    let mut events = Map::new();
    let mut other = false;
    let mut seen = false;
    for event in file.events {
        let want = entry(me, file.agent, event);
        let mine = mesa_hooks(settings, event.0, file.agent);
        events.insert(
            event.0.into(),
            json!(mine.iter().any(|h| is_current(h, &want))),
        );
        other |= mine.iter().any(|h| !is_current(h, &want));
        seen |= !mine.is_empty();
    }
    let installed = events.values().all(|v| *v == true);
    json!({
        "path": file.path.to_str(),
        "installed": installed,
        "stale": other || (!installed && seen),
        "events": events,
    })
}

/// `withoutMesa`: Mesa's entries gone, and a group or event they leave empty; nothing else.
fn without_mesa(settings: &Map<String, Value>, agent: &str) -> Map<String, Value> {
    let Some(Value::Object(old)) = settings.get("hooks") else {
        return settings.clone();
    };
    let mut hooks = Map::new();
    for (event, groups) in old {
        let groups = groups.as_array().map_or(&[][..], Vec::as_slice);
        let mut kept = Vec::new();
        for g in groups {
            let Some(list) = g.get("hooks").and_then(Value::as_array) else {
                kept.push(g.clone());
                continue;
            };
            let own: Vec<Value> = list
                .iter()
                .filter(|h| !h.as_object().is_some_and(|h| is_mesa_hook(h, agent)))
                .cloned()
                .collect();
            if own.len() == list.len() {
                kept.push(g.clone());
            } else if !own.is_empty() {
                let mut g = g.clone();
                g["hooks"] = Value::Array(own);
                kept.push(g);
            }
        }
        if !kept.is_empty() || groups.is_empty() {
            hooks.insert(event.clone(), Value::Array(kept));
        }
    }
    let mut next = settings.clone();
    if hooks.is_empty() && !old.is_empty() {
        next.shift_remove("hooks");
    } else {
        next.insert("hooks".into(), Value::Object(hooks));
    }
    next
}

fn with_changed(mut status: Value, changed: bool) -> Value {
    status["changed"] = json!(changed);
    status
}

/// `installHooks`: one Mesa entry per event, running this mesa; when that is so, nothing is written.
pub fn install(file: &HookFile, me: &[String]) -> Judged<Value> {
    let loaded = match load(&file.path)? {
        Ok(loaded) => loaded,
        Err(message) => return Some(Err(message)),
    };
    let now = status_of(file, &loaded.settings, me);
    let once = file
        .events
        .iter()
        .all(|e| mesa_hooks(&loaded.settings, e.0, file.agent).len() == 1);
    if now["installed"] == true && now["stale"] == false && once {
        return Some(Ok(with_changed(now, false)));
    }
    let mut base = without_mesa(&loaded.settings, file.agent);
    let mut hooks = match base.get("hooks") {
        Some(Value::Object(hooks)) => hooks.clone(),
        _ => Map::new(),
    };
    for event in file.events {
        let mut group = Map::new();
        if let Some(matcher) = event.1 {
            group.insert("matcher".into(), json!(matcher));
        }
        group.insert("hooks".into(), json!([entry(me, file.agent, event)]));
        let list = hooks.entry(event.0).or_insert_with(|| json!([]));
        list.as_array_mut()?.push(Value::Object(group));
    }
    base.insert("hooks".into(), Value::Object(hooks));
    write(&file.path, &loaded, &base)?;
    Some(Ok(with_changed(status_of(file, &base, me), true)))
}

/// `uninstallHooks`: Mesa's entries only; the user's hooks are left as they were.
pub fn uninstall(file: &HookFile, me: &[String]) -> Judged<Value> {
    if !file.path.exists() {
        return Some(Ok(with_changed(status_of(file, &Map::new(), me), false)));
    }
    let loaded = match load(&file.path)? {
        Ok(loaded) => loaded,
        Err(message) => return Some(Err(message)),
    };
    let next = without_mesa(&loaded.settings, file.agent);
    let text = |m: &Map<String, Value>| js_json::stringify(&Value::Object(m.clone()), "");
    let changed = text(&next) != text(&loaded.settings);
    if changed {
        write(&file.path, &loaded, &next)?;
    }
    Some(Ok(with_changed(status_of(file, &next, me), changed)))
}

/// `hookPositions`: `<group>:<hook>` of each event's entry running exactly this mesa.
pub fn positions(
    file: &HookFile,
    settings: &Map<String, Value>,
    me: &[String],
    event: &str,
) -> Vec<String> {
    let command = hook_command(me, file.agent, event);
    groups(settings, event)
        .iter()
        .enumerate()
        .flat_map(|(g, group)| {
            group_hooks(group)
                .iter()
                .enumerate()
                .filter(|(_, h)| h.get("command").and_then(Value::as_str) == Some(command.as_str()))
                .map(move |(h, _)| format!("{g}:{h}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_or_blank_file_reads_as_no_settings_and_bad_json_is_refused() {
        let dir = std::env::temp_dir().join(format!("mesa-hook-file-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for (name, text) in [("empty.json", ""), ("blank.json", " \n\t\n")] {
            let path = dir.join(name);
            fs::write(&path, text).unwrap();
            let loaded = read(&path).unwrap().unwrap();
            assert!(loaded.settings.is_empty(), "{name}");
        }
        let bad = dir.join("bad.json");
        fs::write(&bad, "{").unwrap();
        assert!(
            read(&bad)
                .unwrap()
                .is_err_and(|e| e.contains("not valid JSON"))
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
