//! The person's words for an idle or working Claude Terminal. Claude Code labels what a hook says
//! as not the person, so a small mod Mesa starts it with (templates/claude-mod) submits them as the
//! person's own, past the input box and any draft in it (ADR-0003). It asks for them here, with two
//! events of its own. What it cannot submit, or has not taken in a few seconds, is left to
//! hooks/rewake.rs. It hooks none of Claude Code's settings hook events: on a Team plan only the
//! organization's mods may.

use std::io::Write;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::sessions::input::queue;

/// Set to the session's signal file in a window whose Claude Code was started with the mod.
pub(crate) const LOADED: &str = "MESA_CLAUDE_MOD";

const FILES: [(&str, &str); 3] = [
    (
        ".claude-plugin/plugin.json",
        include_str!("../../templates/claude-mod/.claude-plugin/plugin.json"),
    ),
    (
        "hooks/hooks.json",
        include_str!("../../templates/claude-mod/hooks/hooks.json"),
    ),
    (
        "hooks/register.ts",
        include_str!("../../templates/claude-mod/hooks/register.ts"),
    ),
];

/// `command` started with the mod, its files written to `dir` only when they change; `None` when
/// they cannot be.
pub(crate) fn with_mod(command: &str, dir: &Path) -> Option<String> {
    let rest = command.strip_prefix("claude ")?;
    for (name, text) in FILES {
        let file = dir.join(name);
        if std::fs::read(&file).ok().as_deref() != Some(text.as_bytes()) {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(file.parent()?)
                .ok()?;
            crate::shared::state::write_atomic(&file, text.as_bytes(), 0o600)?;
        }
    }
    let flag = crate::shared::process::shell_word(&format!("--plugin-dir={}", dir.display()));
    Some(format!("claude {flag} {rest}"))
}

/// What the mod asks: `PersonTake` for the oldest words, answered `{ids, text}` or nothing, and
/// `PersonGiven` to say whether Claude Code took them.
pub(super) fn answer(
    call: &Call,
    dir: &Path,
    record: Option<&Value>,
    payload: &Value,
    mut out: impl Write,
) -> ExitCode {
    let Some(r) = record.filter(|r| payload["session_id"] == r["agentSessionId"]) else {
        return ExitCode::SUCCESS;
    };
    let id = r["id"].as_str().unwrap_or_default();
    if payload["hook_event_name"] == "PersonGiven" {
        let ids: Vec<&str> = payload["ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let sent = payload["sent"] == true;
        if queue::given(call, id, &ids, sent).is_err() {
            return ExitCode::FAILURE;
        }
        if !sent {
            super::rewake::notify(dir, id);
        }
        return ExitCode::SUCCESS;
    }
    if !super::rewake::takes(call, r) {
        return ExitCode::SUCCESS;
    }
    // The mod asks again after a failure.
    let Ok(next) = queue::take(call, id) else {
        return ExitCode::FAILURE;
    };
    if let Some((ids, text)) = next {
        let said = json!({"ids": ids, "text": text});
        if writeln!(out, "{said}").and_then(|_| out.flush()).is_err() {
            let _ = queue::given(
                call,
                id,
                &ids.iter().map(String::as_str).collect::<Vec<_>>(),
                false,
            );
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
