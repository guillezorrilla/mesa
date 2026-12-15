//! `mesa usage limits` (#1314): each agent's Plan limits from its newest reading
//! (usage/plan_limits.rs), with when each resets; an agent with no reading has no numbers, never
//! zero. `--refresh` reads Claude Code's again through an idle Structured session.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;

/// The agents whose limits Mesa reads, and their names.
const AGENTS: [(&str, &str); 2] = [("claude", "Claude Code"), ("codex", "Codex")];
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

/// The limit closest to full: the highest percent, then the soonest reset.
fn tightest(limits: &[Value]) -> Option<&Value> {
    limits.iter().max_by(|a, b| {
        let percent = |l: &Value| l["percent"].as_f64().unwrap_or_default();
        let resets = |l: &Value| l["resetsIn"].as_i64().unwrap_or(i64::MAX);
        percent(a)
            .total_cmp(&percent(b))
            .then(resets(b).cmp(&resets(a)))
    })
}

/// One agent's answer at `now`: its reading with each limit's `resetsIn` seconds and its
/// `tightest`, or `status: no-data` with none.
fn entry(agent: &str, name: &str, reading: Option<&Value>, now: i64) -> Value {
    let mut e = json!({"agent": agent, "name": name});
    let Some(r) = reading else {
        e["status"] = json!("no-data");
        return e;
    };
    for key in ["plan", "balance", "at", "source", "session"] {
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

/// Every agent's entry, tightest limit first; those with no numbers last, in Mesa's order.
pub fn entries(readings: &Map<String, Value>, now: i64) -> Vec<Value> {
    let mut all: Vec<Value> = AGENTS
        .iter()
        .map(|(agent, name)| entry(agent, name, readings.get(*agent), now))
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
    let before = crate::usage::plan_limits::read(file)["claude"]["at"].clone();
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
        if crate::usage::plan_limits::read(file)["claude"]["at"] != before {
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
    format!("{name}{plan}: {said}")
}

/// `mesa usage limits [--refresh]`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let file = crate::usage::plan_limits::file(call);
    let refreshed: Vec<Value> = if call.values.given("refresh") {
        vec![refresh_claude(call, &file)]
    } else {
        Vec::new()
    };
    let agents = entries(
        &crate::usage::plan_limits::read(&file),
        crate::shared::state::now_ms(),
    );
    let mut lines: Vec<String> = agents.iter().map(line).collect();
    for r in &refreshed {
        if let Some(reason) = r["reason"].as_str() {
            lines.push(format!("Not refreshed: {reason}"));
        }
    }
    let mut data = json!({"agents": agents});
    if call.values.given("refresh") {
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
                {"label": "Current week (all models)", "kind": "weekly", "percent": 61}
            ]},
            "codex": {"at": "2026-11-16T15:00:00.000Z", "source": "rateLimits", "limits": [
                {"label": "5-hour limit", "kind": "5h", "percent": 80}
            ]}
        });
        let all = entries(readings.as_object().unwrap(), now);
        assert_eq!(all[0]["agent"], "codex");
        assert_eq!(all[0]["stale"], true);
        assert_eq!(all[1]["tightest"]["label"], "Current week (all models)");
        assert_eq!(all[1]["limits"][0]["resetsIn"], 7800);
        assert_eq!(all[1]["stale"], false);
        let none = entries(&Map::new(), now);
        assert_eq!(
            none[0],
            json!({"agent": "claude", "name": "Claude Code", "status": "no-data"})
        );
        assert_eq!(
            line(&all[1]),
            "Claude Code: Current session 20%, resets in 2h 10m; Current week (all models) 61%"
        );
        assert_eq!(in_words(3 * 86_400 + 4 * 3600 + 59), "3d 4h");
    }
}
