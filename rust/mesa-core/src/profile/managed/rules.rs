//! What the Managed config forbids, asked by the owner of each act at the moment of it, so a hook, a
//! launchd job and a process that lives long meet the same answer a command does. An act a rule
//! forbids is `managed_blocked`; while the file is broken every one of them is `managed_invalid`.

use serde_json::{Value, json};

use super::current;
use crate::cli::output::Failure;

/// Refuses an act the company's rules forbid, said as `what` with the `key` that forbids it. Every
/// `managed_blocked` there is comes from here, so a record of refusals is kept from here; what the
/// file itself became is known to `super::current`.
pub fn blocked(key: &str, what: &str) -> Failure {
    let message = format!("{what} by your company");
    super::receipt::note(key, &message);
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

/// How long a sandbox's reach is, from the one that lets Codex do least.
fn reach(sandbox: &str) -> usize {
    let all = ["read-only", "workspace-write", "danger-full-access"];
    all.iter().position(|s| *s == sandbox).unwrap_or(all.len())
}

/// The launch defaults `agents` of a session with the managed Codex values where a mode of its own
/// (a bot's, a shared one's) replaced them; its sandbox is never wider than that mode's. `managed`
/// in them says that Codex gets these values alone, in full and not widened for more folders.
pub fn launched(mut agents: Value, of_mode: bool) -> Value {
    // A broken file starts nothing, so it has no launch to say anything of.
    let Ok(Some(managed)) = current() else {
        return agents;
    };
    let policy = managed.profile("agents.codex.approvalPolicy");
    let sandbox = managed.profile("agents.codex.sandbox");
    if policy.is_none() && sandbox.is_none() || !of_mode && sandbox.is_none() {
        return agents;
    }
    let codex = &mut agents["codex"];
    if let Some(policy) = policy {
        codex["approvalPolicy"] = policy.clone();
    }
    if let Some(sandbox) = sandbox {
        let of = |v: &Value| reach(v.as_str().unwrap_or_default());
        if !of_mode || of(sandbox) < of(&codex["sandbox"]) {
            codex["sandbox"] = sandbox.clone();
        }
    }
    codex["managed"] = json!(true);
    agents
}

/// The managed value of the profile's `dotted`, for a launch the profile has no say in; none while
/// the file is broken, when nothing starts.
pub fn value(dotted: &str) -> Option<String> {
    let managed = current().ok()??;
    managed.profile(dotted)?.as_str().map(str::to_owned)
}

/// Refuses Codex more folders to write to when the company keeps it read-only.
pub fn more_folders(agent: &str) -> Result<(), Failure> {
    let key = "agents.codex.sandbox";
    match current()? {
        Some(managed)
            if agent == "codex" && managed.profile(key).is_some_and(|s| s == "read-only") =>
        {
            Err(blocked(key, "Codex (codex) in other folders is turned off"))
        }
        _ => Ok(()),
    }
}

/// Refuses permission mode `mode` of `agent` (its own words) when it needs what the company
/// forbids, whoever asks for it.
pub fn mode(agent: &str, mode: &str) -> Result<(), Failure> {
    let Some(managed) = current()? else {
        return Ok(());
    };
    let label = crate::agents::command::label(agent);
    let refused = |key: &str| {
        Err(blocked(
            key,
            &format!("{label}'s mode {mode} is turned off"),
        ))
    };
    if agent == "claude" {
        let key = "agents.claude.skipPermissions";
        let off = managed.profile(key).is_some_and(|skips| skips == false);
        return match mode == "bypassPermissions" && off {
            true => refused(key),
            false => Ok(()),
        };
    }
    let presets = crate::agents::permission_modes::CODEX_PRESETS;
    let Some((_, policy, sandbox)) = presets.into_iter().find(|preset| preset.0 == mode) else {
        return Ok(());
    };
    let key = "agents.codex.bypass";
    if sandbox == "dangerFullAccess" && managed.profile(key).is_some_and(|b| b == false) {
        return refused(key);
    }
    let key = "agents.codex.approvalPolicy";
    if managed.profile(key).is_some_and(|p| p != policy) {
        return refused(key);
    }
    let sandbox = match sandbox {
        "readOnly" => "read-only",
        "workspaceWrite" => "workspace-write",
        _ => "danger-full-access",
    };
    let key = "agents.codex.sandbox";
    match managed.profile(key).and_then(Value::as_str) {
        Some(most) if reach(sandbox) > reach(most) => refused(key),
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
