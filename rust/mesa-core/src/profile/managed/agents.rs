//! What the Managed config says of agents: which may start, and the flags, values and modes they start
//! with.

use serde_json::{Map, Value, json};

use super::current;
use super::rules::{blocked, on};
use crate::cli::output::Failure;

/// Refuses to start `agent`, new or again, when the company does not allow it, and any while the
/// managed config is broken or the sign-in it requires is missing. A plain terminal is no agent, but
/// waits for the sign-in too.
pub fn starts(agent: &str) -> Result<(), Failure> {
    let Some(managed) = current()? else {
        return Ok(());
    };
    crate::signin::allows(&managed)?;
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

/// How much Antigravity's mode does with nobody asked, from the one that does least.
fn freedom(mode: &str) -> usize {
    let all = ["plan", "default", "accept-edits", "auto"];
    all.iter().position(|m| *m == mode).unwrap_or(all.len())
}

/// The launch defaults `agents` of a session with the managed values where a mode of its own (a
/// bot's, a shared one's, one set while it ran) replaced them; never wider than that mode's.
/// `managed` in Codex's says that it gets these values alone, in full and not widened for more
/// folders.
pub fn launched(mut agents: Value, of_mode: bool) -> Value {
    // A broken file starts nothing, so it has no launch to say anything of.
    let Ok(Some(managed)) = current() else {
        return agents;
    };
    if managed
        .profile("agents.antigravity.sandbox")
        .is_some_and(|s| s == true)
    {
        agents["antigravity"]["sandbox"] = json!(true);
    }
    if let Some(most) = managed.profile("agents.antigravity.mode") {
        let of = |v: &Value| freedom(v.as_str().unwrap_or_default());
        let own = &mut agents["antigravity"]["mode"];
        if of(most) < of(own) {
            *own = most.clone();
        }
    }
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

/// The managed value of the profile's `dotted`, for one the profile has no say in; none while the
/// file is broken, when nothing starts.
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
    if agent == "antigravity" {
        let key = "agents.antigravity.mode";
        return match managed.profile(key).and_then(Value::as_str) {
            Some(most) if freedom(mode) > freedom(most) => refused(key),
            _ => Ok(()),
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

/// Refuses to start the session of `record`, whose agent or bot the company does not allow.
pub fn session(record: &Map<String, Value>) -> Result<(), Failure> {
    let text = |key: &str| record.get(key).and_then(Value::as_str);
    starts(text("agent").unwrap_or_default())?;
    // A bot's session and its workers have its mode; one from a share has a mode of its own.
    let shared = crate::agents::permission_modes::SHARED;
    match text("permissionMode").is_some_and(|mode| mode != shared) {
        true => on("bots.enabled"),
        false => Ok(()),
    }
}
