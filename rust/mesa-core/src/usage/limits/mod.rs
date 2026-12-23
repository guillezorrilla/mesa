//! `mesa usage limits` (#1314): each installed agent's Plan limits from its newest reading
//! (usage/limits/entries.rs), the sessions' (usage/limits/plan_limits.rs) or the provider's
//! (usage/polling/provider_poll.rs). `--poll` asks the providers when due and `--refresh` now; Claude
//! Code's with its polling off, through an idle Structured session (usage/polling/claude_refresh.rs).

pub mod agents;
pub mod codex_snapshot;
pub mod codex_turn;
pub mod entries;
pub mod message;
pub mod notice;
pub mod plan_limits;
pub mod plan_usage;
pub mod reading;
pub mod reset_time;
pub mod text;

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::usage::polling::{antigravity_poll, provider_poll};

/// Claude Code's account as `claude auth status --json` reports it: signed in, and its plan.
fn claude_account() -> Option<Value> {
    let ran = crate::shared::process::run("claude", &["auth", "status", "--json"], 10)?;
    serde_json::from_str(&ran.stdout).ok()
}

/// Why an installed agent with no reading has none: its `status` and `reason`; `off` says why
/// Antigravity is not read in the background, when it is not.
fn missing(agent: &str, claude: Option<&Value>, file: &Path, off: Option<&str>) -> Value {
    let status = match agent {
        "claude" if claude.is_some_and(|a| a["loggedIn"] == false) => "not-signed-in",
        "codex"
            if crate::shared::process::run("codex", &["login", "status"], 10)
                .is_some_and(|r| !r.ok) =>
        {
            "not-signed-in"
        }
        "antigravity" if crate::usage::polling::antigravity_poll::loading(file) => "loading",
        "antigravity" if let Some(off) = off => {
            let reason = format!("{off}; mesa usage limits --refresh reads it once");
            return json!({"status": "unavailable", "reason": reason});
        }
        _ => "no-data",
    };
    json!({"status": status})
}

/// Whether a read asks the providers too (ADR-0038): never, when due (`--poll`, the app's focused
/// window), or now (`--refresh`).
#[derive(Clone, Copy, PartialEq)]
pub enum Ask {
    Readings,
    WhenDue,
    Now,
}

/// Each installed agent's entry, tightest first, and what the providers were asked; each limit
/// at `usage.limitWarnAt` raises its Inbox notice (usage/limits/notice.rs).
pub fn read(call: &Call, config: &Value, ask: Ask) -> (Vec<Value>, Vec<Value>) {
    let forced = ask == Ask::Now;
    let file = crate::usage::limits::plan_limits::file(call);
    let polled = provider_poll::file(call);
    let found = agents::installed();
    let off = antigravity_poll::off(config);
    let polling = provider_poll::switched_on(config, &polled, &found);
    let mut refreshed: Vec<Value> = Vec::new();
    if ask != Ask::Readings {
        for agent in &polling {
            refreshed.push(provider_poll::poll(&polled, agent, forced));
        }
        if found.contains(&"antigravity") {
            refreshed.push(antigravity_poll::keep_fresh(&file, off.is_none(), forced));
        }
    }
    // With Claude's polling off, a refresh still asks an idle session's /usage, its own report.
    if forced && found.contains(&"claude") && !polling.contains(&"claude") {
        refreshed.push(crate::usage::polling::claude_refresh::refresh(call, &file));
    }
    let claude = found.contains(&"claude").then(claude_account).flatten();
    let mut readings = crate::shared::state::read_object(&file);
    let failed = provider_poll::overlay(&mut readings, &polled, &polling);
    let installed: Vec<(&str, Value)> = found
        .iter()
        .map(|agent| {
            let why = match readings.get(*agent) {
                Some(_) => Value::Null,
                None => missing(agent, claude.as_ref(), &file, off),
            };
            (*agent, why)
        })
        .collect();
    let now = crate::shared::state::now_ms();
    let mut agents = crate::usage::limits::entries::entries(&readings, &installed, now);
    for e in agents.iter_mut() {
        if let Some(poll) = e["agent"].as_str().and_then(|a| failed.get(a)) {
            e["poll"] = poll.clone();
        }
        // A reading names its plan when the agent said it; Claude Code's account says it too.
        if e["agent"] == "claude"
            && e.get("limits").is_some()
            && e.get("plan").is_none()
            && let Some(plan) = claude.as_ref().and_then(|a| a["subscriptionType"].as_str())
        {
            e["plan"] = json!(plan);
        }
    }
    let warn_at = config["usage"]["limitWarnAt"].as_f64().unwrap_or(80.0);
    crate::usage::limits::notice::raise(call, &agents, warn_at);
    (agents, refreshed)
}

/// `mesa usage limits [--refresh]`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let ask = if call.values.given("refresh") {
        Ask::Now
    } else if call.values.given("poll") {
        Ask::WhenDue
    } else {
        Ask::Readings
    };
    let (agents, refreshed) = read(call, &config, ask);
    let mut lines: Vec<String> = agents
        .iter()
        .map(crate::usage::limits::text::line)
        .collect();
    for r in &refreshed {
        if let Some(reason) = r["reason"].as_str() {
            lines.push(format!("Not refreshed: {reason}"));
        }
    }
    let mut data = json!({"agents": agents});
    if ask != Ask::Readings {
        data["refreshed"] = json!(refreshed);
    }
    Some(say_data(call.json, &data, &lines.join("\n")))
}
