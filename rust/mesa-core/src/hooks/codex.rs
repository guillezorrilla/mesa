//! Codex's hooks as core's agents/codex/hooks.ts keeps them: Mesa's entries in `hooks.json`
//! (hooks/file.rs), the trust Codex records in `config.toml` (read, never granted), and Mesa's rules
//! file for its commands (agents/mesa-commands.ts).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::hooks::file::{self as hook_file, Event, HookFile, Judged};

const EVENTS: &[Event] = &[
    ("SessionStart", None, false),
    ("UserPromptSubmit", None, false),
    ("PermissionRequest", None, false),
    ("PostToolUse", None, false),
    ("Interrupt", None, false),
    ("SubagentStart", None, false),
    ("SubagentStop", None, false),
    ("Stop", None, false),
    ("SessionEnd", None, false),
];

const TRUST_HINT: &str = "The next Codex start asks you to review hooks: choose \"Review hooks\" in \"Hooks need review\" and trust Mesa's entries.";

/// `MESA_SESSION_COMMANDS`: the commands a session's agent runs unasked.
const COMMANDS: [&str; 7] = [
    "mesa vault context",
    "mesa vault search",
    "mesa vault read",
    "mesa vault goals",
    "mesa decisions evaluate",
    "mesa decisions advise",
    "mesa vault save",
];

/// `CODEX_MESA_RULES`: one allowed prefix per command.
fn rules_text() -> String {
    COMMANDS
        .iter()
        .map(|c| {
            let words: Vec<&str> = c.split(' ').collect();
            format!(
                "prefix_rule(pattern={}, decision=\"allow\")\n",
                json!(words)
            )
        })
        .collect()
}

/// `codexHome`: CODEX_HOME when set, else `~/.codex`.
pub fn home(home: &Path) -> PathBuf {
    match std::env::var_os("CODEX_HOME").filter(|h| !h.is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => home.join(".codex"),
    }
}

fn file(codex: &Path) -> HookFile {
    HookFile {
        path: codex.join("hooks.json"),
        agent: "codex",
        events: EVENTS,
    }
}

fn rules_path(codex: &Path) -> PathBuf {
    codex.join("rules/mesa.rules")
}

/// `rulesInstalled`: whether Mesa's rules file holds this mesa's rules.
fn rules_installed(codex: &Path) -> bool {
    fs::read(rules_path(codex)).is_ok_and(|t| t == rules_text().as_bytes())
}

/// `hooksStatus`: Mesa's entries, Codex's trust in each, and the rules file.
pub fn status(codex: &Path, me: &[String]) -> Judged<Value> {
    let file = file(codex);
    let settings = match hook_file::load(&file.path)? {
        Ok(loaded) => loaded.settings,
        Err(message) => return Some(Err(message)),
    };
    let mut status = hook_file::status_of(&file, &settings, me);
    let config = codex.join("config.toml");
    // Only a file read with certainty answers; core's refusal of a bad one is the original's.
    let state = if config.exists() {
        crate::hooks::codex_trust::state(&config)?
    } else {
        Map::new()
    };
    // Codex canonicalizes its hook source, including a symlinked CODEX_HOME.
    let source = if file.path.exists() {
        fs::canonicalize(&file.path).ok()?
    } else {
        file.path.clone()
    };
    let source = source.to_str()?;
    let mut trusted = Map::new();
    for (event, _, _) in EVENTS {
        let snake: String = event
            .chars()
            .enumerate()
            .flat_map(|(i, c)| match (i, c.is_ascii_uppercase()) {
                (0, _) | (_, false) => vec![c.to_ascii_lowercase()],
                _ => vec!['_', c.to_ascii_lowercase()],
            })
            .collect();
        let at = hook_file::positions(&file, &settings, me, event);
        let all = !at.is_empty()
            && at
                .iter()
                .all(|p| state.get(&format!("{source}:{snake}:{p}")) == Some(&json!(true)));
        trusted.insert((*event).into(), json!(all));
    }
    let every = trusted.values().all(|v| *v == true);
    status["trusted"] = Value::Object(trusted);
    status["hint"] = json!(if every { "" } else { TRUST_HINT });
    status["rulesPath"] = json!(rules_path(codex).to_str()?);
    status["rules"] = json!(rules_installed(codex));
    Some(Ok(status))
}

/// `installHooks`: Mesa's hooks and its rules file; only the hooks ask for trust.
pub fn install(codex: &Path, me: &[String]) -> Judged<Value> {
    let result = match hook_file::install(&file(codex), me)? {
        Ok(result) => result,
        Err(message) => return Some(Err(message)),
    };
    let rules = !rules_installed(codex);
    if rules {
        let path = rules_path(codex);
        fs::create_dir_all(path.parent()?).ok()?;
        crate::shared::state::write_atomic(&path, rules_text().as_bytes(), 0o666)?;
    }
    let changed = result["changed"] == true;
    let mut status = match status(codex, me)? {
        Ok(status) => status,
        Err(message) => return Some(Err(message)),
    };
    if changed {
        status["hint"] = json!(TRUST_HINT);
    }
    status["changed"] = json!(changed || rules);
    Some(Ok(status))
}

/// `uninstallHooks`: Mesa's hooks and its rules file.
pub fn uninstall(codex: &Path, me: &[String]) -> Judged<Value> {
    let result = match hook_file::uninstall(&file(codex), me)? {
        Ok(result) => result,
        Err(message) => return Some(Err(message)),
    };
    let path = rules_path(codex);
    let rules = path.exists();
    if rules {
        fs::remove_file(&path).ok()?;
    }
    let mut status = match status(codex, me)? {
        Ok(status) => status,
        Err(message) => return Some(Err(message)),
    };
    status["changed"] = json!(result["changed"] == true || rules);
    Some(Ok(status))
}
