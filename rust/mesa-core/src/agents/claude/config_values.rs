//! `mesa sessions config <session> [keys...]` (agents/claude/config-values.ts `claudeConfigValues`,
//! #1218, through sessions/service/input.ts `config`): the value of each Claude Code `/config` key
//! for a session's folder, read from where Claude Code keeps it: its global config, then its
//! settings (the project's local file, its shared one, the user's), else its default.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::cli::dispatch::Call;

/// `FIELDS`: the field path of each key /config names differently.
const FIELDS: [(&str, &str); 18] = [
    ("autoCompact", "autoCompactEnabled"),
    ("autoScroll", "autoScrollEnabled"),
    ("checkpoints", "fileCheckpointingEnabled"),
    ("editor", "editorMode"),
    ("gitignore", "respectGitignore"),
    ("notifChannel", "preferredNotifChannel"),
    ("permissionMode", "permissions.defaultMode"),
    ("prStatus", "prStatusFooterEnabled"),
    ("progressBar", "terminalProgressBarEnabled"),
    ("recap", "awaySummaryEnabled"),
    ("reduceMotion", "prefersReducedMotion"),
    ("remoteControl", "remoteControlAtStartup"),
    ("thinking", "alwaysThinkingEnabled"),
    ("timestamps", "showMessageTimestamps"),
    ("tips", "spinnerTipsEnabled"),
    ("turnDuration", "showTurnDuration"),
    ("workflows", "enableWorkflows"),
    ("worktreeBaseRef", "worktree.baseRef"),
];

/// config-settings.ts SETTINGS' `fallback`: a key's value when none is saved.
const FALLBACKS: &[(&str, &str)] = &[
    ("notifChannel", "auto"),
    ("inputNeededNotifEnabled", "false"),
    ("agentPushNotifEnabled", "false"),
    ("editor", "normal"),
    ("copyOnSelect", "true"),
    ("copyFullResponse", "false"),
    ("promptSuggestionEnabled", "true"),
    ("gitignore", "true"),
    ("autoConnectIde", "false"),
    ("autoInstallIdeExtension", "true"),
    ("externalEditorContext", "false"),
    ("diffTool", "auto"),
    ("leftArrowOpensAgents", "true"),
    ("defaultToAgentsView", "false"),
    ("theme", "dark"),
    ("reduceMotion", "false"),
    ("autoScroll", "true"),
    ("progressBar", "true"),
    ("tips", "true"),
    ("turnDuration", "true"),
    ("timeFormat", "auto"),
    ("timestamps", "false"),
    ("prStatus", "true"),
    ("verbose", "false"),
    ("recap", "true"),
    ("model", "default"),
    ("outputStyle", "default"),
    ("thinking", "true"),
    ("autoCompact", "true"),
    ("idleCompaction", "true"),
    ("permissionMode", "default"),
    ("useAutoModeDuringPlan", "true"),
    ("checkpoints", "true"),
    ("worktreeBaseRef", "fresh"),
    ("remoteControl", "default"),
    ("workflowKeywordTriggerEnabled", "true"),
    ("workflowSizeGuideline", "unrestricted"),
];

/// `readObject`: a JSON file's object; empty when missing or not one (Claude Code may be writing it).
fn read_object(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    match crate::shared::formats::js_json::parse(&text) {
        Some(Some(v @ Value::Object(_))) => v,
        _ => Value::Object(Map::new()),
    }
}

/// `at`: `object`'s plain value at dotted `path`, as /config shows it.
fn at(object: &Value, path: &str) -> Option<String> {
    let value = path.split('.').try_fold(object, |v, part| v.get(part))?;
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => n.as_f64().map(crate::shared::formats::js_json::number_text),
        _ => None,
    }
}

/// `claudeConfigValues`: each of `keys`' current value for a session in `cwd`, in order; a key
/// with no saved value and no known default is left out.
pub fn values(keys: &[String], cwd: &Path, home: &Path) -> Map<String, Value> {
    let config_dir = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty());
    let global = read_object(
        &config_dir
            .clone()
            .map_or_else(|| home.to_path_buf(), PathBuf::from)
            .join(".claude.json"),
    );
    // Latest first: the project's local file beats its shared one, which beats the user's.
    let user = config_dir.map_or_else(|| home.join(".claude"), PathBuf::from);
    let sources = [
        global,
        read_object(&cwd.join(".claude/settings.local.json")),
        read_object(&cwd.join(".claude/settings.json")),
        read_object(&user.join("settings.json")),
    ];
    let mut out = Map::new();
    for key in keys {
        let field = FIELDS
            .iter()
            .find(|(k, _)| k == key)
            .map_or(key.as_str(), |(_, f)| f);
        let fallback = FALLBACKS.iter().find(|(k, _)| k == key).map(|(_, v)| *v);
        let value = sources.iter().find_map(|o| at(o, field));
        // Claude Code reads a saved `emacs` editor as normal.
        let shown = match value {
            Some(v) if v == "emacs" && key == "editor" => Some("normal".to_owned()),
            Some(v) => Some(v),
            None => fallback.map(str::to_owned),
        };
        if let Some(shown) = shown
            && !out.contains_key(key)
        {
            out.insert(key.clone(), Value::String(shown));
        }
    }
    out
}

/// `mesa sessions config`: the session's record (store.get), its folder, then the values.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let dir = crate::profile::context::path_of(call, "sessions");
    let r = match crate::sessions::record::store::record(Path::new(&dir), id) {
        Ok(r) => r,
        Err(failure) => return Some(failure.answer(json)),
    };
    let folder = match crate::sessions::host::live_chat::folder(call, &r) {
        Some(Ok(folder)) => folder,
        Some(Err(code)) => return Some(code),
        None => {
            let message = format!("session {id}'s project does not read");
            return Some(crate::cli::output::Failure::internal(message).answer(json));
        }
    };
    let home = PathBuf::from(crate::profile::context::home());
    let data = values(call.rest("keys"), Path::new(&folder), &home);
    let text: Vec<String> = data
        .iter()
        .map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default()))
        .collect();
    Some(crate::cli::output::say_data(
        json,
        &Value::Object(data),
        &text.join("\n"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_comes_from_the_first_file_that_saves_it_else_its_default() {
        let root = std::env::temp_dir().join(format!("mesa-config-values-{}", std::process::id()));
        let cwd = root.join("project");
        std::fs::create_dir_all(cwd.join(".claude")).unwrap();
        std::fs::write(
            root.join(".claude.json"),
            r#"{"editorMode":"emacs","verbose":true}"#,
        )
        .unwrap();
        std::fs::write(
            cwd.join(".claude/settings.json"),
            r#"{"permissions":{"defaultMode":"plan"},"verbose":false,"n":2.0}"#,
        )
        .unwrap();
        let keys: Vec<String> = [
            "editor",
            "verbose",
            "permissionMode",
            "theme",
            "n",
            "unknown",
        ]
        .map(String::from)
        .to_vec();
        let got = values(&keys, &cwd, &root);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            Value::Object(got),
            serde_json::json!({"editor": "normal", "verbose": "true", "permissionMode": "plan", "theme": "dark", "n": "2"})
        );
    }
}
