//! `mesa usage limits` (#1314): each installed agent's Plan limits from its newest reading
//! (usage/plan_limits.rs), with when each resets; an agent with no reading has a `status` saying
//! why, never zero. Antigravity is read here (usage/antigravity_limits.rs) every 15 minutes;
//! `--refresh` reads it now, and Claude Code's again through an idle Structured session.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;

/// The agents whose limits Mesa reads: their names, and the program that shows one is installed.
const AGENTS: [(&str, &str, &str); 3] = [
    ("claude", "Claude Code", "claude"),
    ("codex", "Codex", "codex"),
    ("antigravity", "Antigravity", "agy"),
];
/// A reading older than this is marked `stale`.
const STALE_MS: i64 = 30 * 60_000;
/// How long `--refresh` waits for Claude's `/usage` reply.
const REFRESH_MS: u64 = 15_000;

/// `2h 10m`, `3d 4h`, `5m`: how long `secs` is, to the minute.
fn in_words(secs: i64) -> String {
    let (d, h, m) = (secs / 86_400, secs / 3600 % 24, secs / 60 % 60);
    match (d, h) {
        (0, 0) => format!("{m}m"),
        (0, _) => format!("{h}h {m}m"),
        _ => format!("{d}d {h}h"),
    }
}

/// What a person calls a limit's window: `5-hour`, `Daily`, `Weekly`, or the model's `Opus weekly`.
pub fn window(limit: &Value) -> String {
    match (limit["kind"].as_str(), limit["model"].as_str()) {
        (Some("weekly-model"), Some(model)) => format!("{model} weekly"),
        (Some("weekly" | "weekly-model"), _) => "Weekly".to_owned(),
        (Some("daily"), _) => "Daily".to_owned(),
        (Some("5h") | None, _) => "5-hour".to_owned(),
        (Some("extra-usage"), _) => "Extra usage".to_owned(),
        (Some("monthly"), Some(model)) => format!("{model} monthly"),
        // A window Mesa has no word for keeps its own, capitalised (`monthly`).
        (Some(kind), _) => kind[..1].to_uppercase() + &kind[1..],
    }
}

/// The limit closest to full: the highest percent, then the soonest reset. Extra usage is money
/// past the plan, not a plan limit, so it is never the tightest.
fn tightest(limits: &[Value]) -> Option<&Value> {
    let plan = limits.iter().filter(|l| l["kind"] != "extra-usage");
    plan.max_by(|a, b| {
        let percent = |l: &Value| l["percent"].as_f64().unwrap_or_default();
        let resets = |l: &Value| l["resetsIn"].as_i64().unwrap_or(i64::MAX);
        percent(a)
            .total_cmp(&percent(b))
            .then(resets(b).cmp(&resets(a)))
    })
}

/// One agent's answer at `now`: its reading with each limit's `resetsIn` seconds and its
/// `tightest`; with none, `missing` (its `status` and `reason`), or a failed read's.
fn entry(agent: &str, name: &str, reading: Option<&Value>, missing: &Value, now: i64) -> Value {
    let mut e = json!({"agent": agent, "name": name});
    let Some(r) = reading else {
        for key in ["status", "reason"] {
            if let Some(v) = missing.get(key) {
                e[key] = v.clone();
            }
        }
        return e;
    };
    if r.get("status").is_some() {
        for key in ["status", "reason", "at"] {
            if let Some(v) = r.get(key) {
                e[key] = v.clone();
            }
        }
        return e;
    }
    for key in ["plan", "balance", "resetCredits", "at", "source", "session"] {
        if let Some(v) = r.get(key) {
            e[key] = v.clone();
        }
    }
    let at = r["at"].as_str().and_then(crate::shared::schema::iso_ms);
    e["stale"] = json!(at.is_none_or(|at| now - at > STALE_MS));
    let limits: Vec<Value> = r["limits"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| {
            let mut l = l.clone();
            l["window"] = json!(window(&l));
            if let Some(resets) = l["resets"].as_str().and_then(crate::shared::schema::iso_ms) {
                l["resetsIn"] = json!(((resets - now) / 1000).max(0));
            }
            l
        })
        .collect();
    if let Some(t) = tightest(&limits) {
        e["tightest"] = t.clone();
    }
    e["limits"] = json!(limits);
    e
}

/// Each installed agent's entry (its id, and its `missing` status), tightest limit first; those
/// with no numbers last, in Mesa's order.
pub fn entries(readings: &Map<String, Value>, installed: &[(&str, Value)], now: i64) -> Vec<Value> {
    let name = |agent: &str| {
        AGENTS
            .iter()
            .find(|a| a.0 == agent)
            .map_or(agent, |a| a.1)
            .to_owned()
    };
    let mut all: Vec<Value> = installed
        .iter()
        .map(|(agent, missing)| entry(agent, &name(agent), readings.get(*agent), missing, now))
        .collect();
    let percent = |e: &Value| e["tightest"]["percent"].as_f64().unwrap_or(-1.0);
    all.sort_by(|a, b| percent(b).total_cmp(&percent(a)));
    all
}

/// An idle Structured Claude Code session whose host answers, by its record.
fn idle_structured_claude(call: &Call) -> Option<String> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let hosts = crate::profile::context::path_of(call, "hosts");
    let records = crate::sessions::record::store::readable(Path::new(&dir))?;
    records.into_iter().find_map(|r| {
        let id = r.get("id")?.as_str()?;
        let idle = r.get("agent")? == "claude"
            && r.get("view").and_then(Value::as_str) == Some("structured")
            && r.get("endedAt").is_none()
            && r.get("sleeping").is_none()
            && r.get("lastState")?["state"] == "idle";
        let socket = Path::new(&hosts).join(format!("{id}.sock"));
        let answers =
            || crate::sessions::host::client::ask(&socket, r#"{"type":"ping"}"#).is_some();
        (idle && answers()).then(|| id.to_owned())
    })
}

/// `--refresh`: `/usage` sent to an idle Structured Claude Code session, and its reply waited
/// for; what happened, for the answer.
fn refresh_claude(call: &Call, file: &Path) -> Value {
    let Some(id) = idle_structured_claude(call) else {
        return json!({"agent": "claude", "read": false, "reason": "no idle Structured Claude Code session to run /usage in"});
    };
    let before = crate::usage::plan_limits::read(file)
        .get("claude")
        .map(|c| c["at"].clone())
        .clone();
    // Sent as the chat's Check usage sends it (mesa send: its guardrail and refusals).
    let flags = crate::sessions::input::send::Flags {
        no_from: true,
        ..Default::default()
    };
    let sent = crate::cli::output::quietly(|| {
        crate::sessions::input::send::sent_with(call, &id, "/usage", None, flags)
    })
    .is_some_and(|sent| sent.is_ok());
    let mut waited = 0;
    while sent && waited < REFRESH_MS {
        if crate::usage::plan_limits::read(file)
            .get("claude")
            .map(|c| c["at"].clone())
            != before
        {
            return json!({"agent": "claude", "read": true, "session": id});
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        waited += 200;
    }
    let reason = if sent {
        "its /usage reply did not come in 15 s"
    } else {
        "mesa send refused /usage"
    };
    json!({"agent": "claude", "read": false, "session": id, "reason": reason})
}

/// One agent's line: its limits, or why it has none.
fn line(e: &Value) -> String {
    let name = e["name"].as_str().unwrap_or_default();
    let plan = e["plan"]
        .as_str()
        .map(|p| format!(" ({p})"))
        .unwrap_or_default();
    let limits: Vec<String> = e["limits"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| {
            let resets = l["resetsIn"]
                .as_i64()
                .map(|s| format!(", resets in {}", in_words(s)))
                .unwrap_or_default();
            format!(
                "{} {}%{resets}",
                l["label"].as_str().unwrap_or_default(),
                crate::shared::js_json::number_text(l["percent"].as_f64().unwrap_or_default())
            )
        })
        .collect();
    let said = match e["status"].as_str() {
        Some(status) => e["reason"]
            .as_str()
            .map_or_else(|| status.to_owned(), |r| format!("{status}: {r}")),
        None if e["stale"] == true => format!("{} (stale)", limits.join("; ")),
        None => limits.join("; "),
    };
    let from = match e["source"].as_str() {
        Some("poll") => " (polled)",
        Some("/usage" | "rateLimits") => " (from a session)",
        Some(s) if s.starts_with("agy") => " (from agy)",
        Some(_) => "",
        None => "",
    };
    let poll = e["poll"]["reason"]
        .as_str()
        .map(|r| format!("; poll failed: {r}"))
        .unwrap_or_default();
    format!("{name}{plan}: {said}{from}{poll}")
}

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
        "antigravity" if crate::usage::antigravity_limits::loading(file) => "loading",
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
/// at `usage.limitWarnAt` raises its Inbox notice (usage/limit_notice.rs).
pub fn read(call: &Call, config: &Value, ask: Ask) -> (Vec<Value>, Vec<Value>) {
    let forced = ask == Ask::Now;
    let hidden = config["appearance"]["statusBarHidden"]
        .as_array()
        .is_some_and(|h| h.iter().any(|a| a == "antigravity"));
    let off = match (config["usage"]["limits"]["antigravity"] == "off", hidden) {
        (true, _) => Some("usage.limits.antigravity is off"),
        (false, true) => Some("its status bar chip is hidden"),
        (false, false) => None,
    };
    let on = off.is_none();
    let file = crate::usage::plan_limits::file(call);
    let found: Vec<&str> = AGENTS
        .iter()
        .filter(|a| crate::shared::which::on_path(a.2))
        .map(|a| a.0)
        .collect();
    let mut refreshed: Vec<Value> = Vec::new();
    let polled = crate::usage::provider_poll::file(call);
    let polling: Vec<&str> = crate::usage::provider_poll::AGENTS
        .into_iter()
        .filter(|a| found.contains(a))
        .filter(|a| {
            let on = crate::usage::provider_poll::on(config, a);
            if !on {
                crate::usage::provider_poll::forget(&polled, a);
            }
            on
        })
        .collect();
    if ask != Ask::Readings {
        for agent in &polling {
            refreshed.push(crate::usage::provider_poll::poll(&polled, agent, forced));
        }
        if found.contains(&"antigravity") {
            refreshed.push(crate::usage::antigravity_limits::keep_fresh(
                &file, on, forced,
            ));
        }
    }
    // With Claude's polling off, a refresh still asks an idle session's /usage, its own report.
    if forced && found.contains(&"claude") && !polling.contains(&"claude") {
        refreshed.push(refresh_claude(call, &file));
    }
    let claude = found.contains(&"claude").then(claude_account).flatten();
    let mut readings = crate::usage::plan_limits::read(&file);
    let failed = crate::usage::provider_poll::overlay(&mut readings, &polled, &polling);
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
    let mut agents = entries(&readings, &installed, crate::shared::state::now_ms());
    for e in agents.iter_mut() {
        if let Some(poll) = e["agent"].as_str().and_then(|a| failed.get(a)) {
            e["poll"] = poll.clone();
        }
    }
    let plan = claude.as_ref().and_then(|a| a["subscriptionType"].as_str());
    for e in agents
        .iter_mut()
        .filter(|e| e["agent"] == "claude" && e.get("status").is_none())
    {
        if let Some(plan) = plan.filter(|_| e.get("plan").is_none()) {
            e["plan"] = json!(plan);
        }
    }
    let warn_at = config["usage"]["limitWarnAt"].as_f64().unwrap_or(80.0);
    crate::usage::limit_notice::raise(call, &agents, warn_at);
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
    let mut lines: Vec<String> = agents.iter().map(line).collect();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agents_come_tightest_first_and_none_reads_as_zero() {
        let now = crate::shared::schema::iso_ms("2026-11-16T16:00:00.000Z").unwrap();
        let readings = json!({
            "claude": {"at": "2026-11-16T15:50:00.000Z", "source": "/usage", "limits": [
                {"label": "Current session", "kind": "5h", "percent": 20, "resets": "2026-11-16T18:10:00.000Z"},
                {"label": "Current week (all models)", "kind": "weekly", "percent": 61},
                {"label": "Extra usage", "kind": "extra-usage", "percent": 100}
            ]},
            "codex": {"at": "2026-11-16T15:00:00.000Z", "source": "rateLimits", "limits": [
                {"label": "5-hour limit", "kind": "5h", "percent": 80}
            ]}
        });
        let both = [("claude", Value::Null), ("codex", Value::Null)];
        let all = entries(readings.as_object().unwrap(), &both, now);
        assert_eq!(all[0]["agent"], "codex");
        assert_eq!(all[0]["stale"], true);
        assert_eq!(all[1]["tightest"]["label"], "Current week (all models)");
        assert_eq!(all[1]["limits"][0]["resetsIn"], 7800);
        assert_eq!(all[1]["stale"], false);
        let none = entries(
            &Map::new(),
            &[("claude", json!({"status": "no-data"}))],
            now,
        );
        assert_eq!(
            none,
            [json!({"agent": "claude", "name": "Claude Code", "status": "no-data"})]
        );
        let failed = json!({"antigravity": {"at": "2026-11-16T15:55:00.000Z", "status": "not-signed-in", "reason": "agy is not signed in; run agy login"}});
        let failed = entries(
            failed.as_object().unwrap(),
            &[("antigravity", Value::Null)],
            now,
        );
        assert_eq!(failed[0]["status"], "not-signed-in");
        assert!(failed[0].get("limits").is_none());
        assert_eq!(
            line(&all[1]),
            "Claude Code: Current session 20%, resets in 2h 10m; Current week (all models) 61%; Extra usage 100% (from a session)"
        );
        assert_eq!(in_words(3 * 86_400 + 4 * 3600 + 59), "3d 4h");
    }
}
