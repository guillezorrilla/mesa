//! What the Managed config forbids, asked by the owner of each act at the moment of it, so a hook, a
//! launchd job and a process that lives long meet the same answer a command does. An act a rule
//! forbids is `managed_blocked`; while the file is broken every one of them is `managed_invalid`.

use serde_json::json;

use super::current;
use crate::cli::output::Failure;

/// Refuses an act the company's rules forbid, said as `what` with the `key` that forbids it.
pub fn blocked(key: &str, what: &str) -> Failure {
    let message = format!("{what} by your company");
    Failure::new("managed_blocked", message).with(json!({"key": key}))
}

/// Refuses an act that `key` governs: turned off with `false`, or the managed config is broken.
pub fn on(key: &str) -> Result<(), Failure> {
    match current()? {
        Some(managed) if managed.only(key) == false => Err(blocked(key, &off(key))),
        _ => Ok(()),
    }
}

/// How a switch that is off is said.
fn off(key: &str) -> String {
    let what = match key {
        "phone.pairing" => "the phone is",
        "slack.enabled" => "Slack is",
        _ => key,
    };
    format!("{what} turned off")
}

/// Refuses to start `agent`, new or again, when the company does not allow it, and any while the
/// managed config is broken. A plain terminal is no agent.
pub fn starts(agent: &str) -> Result<(), Failure> {
    let Some(managed) = current()? else {
        return Ok(());
    };
    let allowed = managed.only("agents.allowed").as_array();
    match allowed.is_some_and(|names| !names.iter().any(|name| name == agent)) {
        true if agent != "terminal" => Err(blocked(
            "agents.allowed",
            &format!(
                "{} ({agent}) is not allowed",
                crate::agents::command::label(agent)
            ),
        )),
        _ => Ok(()),
    }
}

/// Refuses a `program` that would send something off this Mac while the managed config is broken.
pub fn program(program: &str, args: &[&str]) -> Result<(), Failure> {
    let name = program.rsplit('/').next().unwrap_or(program);
    let sends = match name {
        // A version is asked of the tool alone.
        "gh" | "twg" | "gcloud" | "brew" => args != ["--version"],
        "git" => {
            let verbs = ["fetch", "pull", "push", "clone", "ls-remote"];
            args.iter().any(|word| verbs.contains(word))
        }
        _ => false,
    };
    match sends {
        true => current().map(drop),
        false => Ok(()),
    }
}
