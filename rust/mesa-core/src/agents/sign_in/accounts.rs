//! Which agents are on this computer and signed in, each asked by its own program. Their sign-ins are
//! never read.

use serde_json::{Value, json};

use super::ways::WAYS;
use crate::agents::command::{binary, label};
use crate::agents::first_run::{trust, welcome};
use crate::shared::process::run;

/// Claude Code's account as `claude auth status --json` reports it: signed in, and its plan.
pub fn claude() -> Option<Value> {
    let ran = run("claude", &["auth", "status", "--json"], 10)?;
    serde_json::from_str(&ran.stdout).ok()
}

/// Whether `agent` is signed in; none when it does not say.
pub fn signed_in(agent: &str) -> Option<bool> {
    match agent {
        "claude" => claude()?["loggedIn"].as_bool(),
        "codex" => Some(run("codex", &["login", "status"], 10)?.ok),
        "antigravity" => crate::usage::polling::antigravity_limits::signed_in(),
        _ => None,
    }
}

/// Each agent: its program there or not, and signed in or not.
pub fn all() -> Vec<Value> {
    std::thread::scope(|scope| {
        let asked = WAYS.each_ref().map(|way| {
            scope.spawn(|| {
                let there = binary(way.agent)
                    .is_some_and(|(program, _)| crate::shared::programs::which::on_path(program));
                let signed_in = there.then(|| signed_in(way.agent)).flatten();
                json!({
                    "agent": way.agent,
                    "name": label(way.agent),
                    "installed": there,
                    "signedIn": signed_in,
                    // Pages of its own that the person has not answered, and what they said of folders.
                    "asks": signed_in == Some(true) && welcome::asks(way.agent),
                    "trust": trust::answered(),
                })
            })
        });
        asked.map(|one| one.join().unwrap_or(Value::Null)).into()
    })
}
