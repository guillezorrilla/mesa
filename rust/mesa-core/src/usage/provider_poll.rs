//! Polled readings (ADR-0038): Claude Code's and Codex's Plan limits asked of the provider
//! (usage/claude_poll.rs, usage/codex_account.rs) on orca's schedule, kept in the profile's
//! `usage-polled.json` apart from what sessions report, so switching polling off drops them and
//! keeps the sessions'. A failed read keeps the last numbers and backs off; a sign-in failure
//! waits for a refresh.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::shared::js_json::copy_keys;
use crate::shared::state::{change_object, now_ms, read_object};
use crate::usage::reading::NoReading;

/// The agents Mesa polls.
const AGENTS: [&str; 2] = ["claude", "codex"];
/// A poll this recent is not repeated: the app polls on its return to the front past it.
pub const FRESH_MS: i64 = 5 * 60_000;
/// Why one read within FRESH_MS is not read again.
pub const READ_RECENTLY: &str = "read in the last 5 minutes";
/// The first back-off after a failed read, doubled for each failure after it, up to MAX_BACKOFF_MS.
const BACKOFF_MS: i64 = 15 * 60_000;
const MAX_BACKOFF_MS: i64 = 2 * 60 * 60_000;
/// What a read keeps while it is the newest; the rest is the poll's own bookkeeping.
const READING: [&str; 6] = ["at", "source", "plan", "balance", "limits", "resetCredits"];

/// The profile's polled readings, one per agent.
pub fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("usage-polled.json")
}

/// Whether `usage.polling.<agent>` is on (the default).
pub fn on(config: &Value, agent: &str) -> bool {
    config["usage"]["polling"][agent] != "off"
}

/// What asking `agent`'s provider came to: `read`, or why it was not.
pub fn outcome(agent: &str, not_read: Option<&str>) -> Value {
    let mut asked = json!({"agent": agent, "read": not_read.is_none()});
    if let Some(reason) = not_read {
        asked["reason"] = json!(reason);
    }
    asked
}

/// The next state of `agent` after a read at `now`: the reading, or the failure beside the
/// last numbers, with when to try again.
fn after(old: Option<&Value>, result: Result<Value, NoReading>, now: i64) -> Value {
    let at = crate::shared::state::iso(now);
    match result {
        Ok(reading) => {
            let mut next = json!({"at": at, "source": "poll"});
            for (key, v) in reading.as_object().into_iter().flatten() {
                next[key] = v.clone();
            }
            next["triedAt"] = json!(at);
            next
        }
        Err((status, reason)) => {
            let mut next = json!({});
            if let Some(old) = old {
                copy_keys(old, &mut next, &READING);
            }
            let failures = old.and_then(|o| o["failures"].as_i64()).unwrap_or(0) + 1;
            let wait = (BACKOFF_MS << (failures - 1).min(4)).min(MAX_BACKOFF_MS);
            next["triedAt"] = json!(at);
            next["status"] = json!(status);
            next["reason"] = json!(reason);
            next["failures"] = json!(failures);
            if status == "not-signed-in" {
                next["held"] = json!(true);
            } else {
                next["retryAt"] = json!(crate::shared::state::iso(now + wait));
            }
            next
        }
    }
}

/// Why `state` is not polled now without a refresh, if it is not.
fn not_due(state: Option<&Value>, now: i64) -> Option<&'static str> {
    let state = state?;
    let ms = |key: &str| state[key].as_str().and_then(crate::shared::schema::iso_ms);
    if state["held"] == true {
        Some("Not signed in; refresh to try again")
    } else if ms("retryAt").is_some_and(|at| now < at) {
        Some("backing off after a failed read")
    } else if ms("triedAt").is_some_and(|at| now - at < FRESH_MS) {
        Some(READ_RECENTLY)
    } else {
        None
    }
}

/// The agents of `found` whose polling is on; another's polled figures are dropped.
pub fn switched_on(config: &Value, file: &Path, found: &[&str]) -> Vec<&'static str> {
    let (on, off): (Vec<&str>, Vec<&str>) = AGENTS
        .into_iter()
        .filter(|agent| found.contains(agent))
        .partition(|agent| on(config, agent));
    for agent in off {
        forget(file, agent);
    }
    on
}

/// `agent` polled now when `forced` (a refresh), else when due; what happened.
pub fn poll(file: &Path, agent: &str, forced: bool) -> Value {
    let now = now_ms();
    if !forced && let Some(why) = not_due(read_object(file).get(agent), now) {
        return outcome(agent, Some(why));
    }
    let result = match agent {
        "claude" => crate::usage::claude_poll::read(),
        "codex" => crate::usage::codex_account::read(),
        _ => Err(("unavailable", format!("Mesa does not poll {agent}"))),
    };
    let failed = result.as_ref().err().map(|(_, reason)| reason.clone());
    let _ = change_object(file, |all| {
        let next = after(all.get(agent), result, now);
        all.insert(agent.to_owned(), next);
        Some(())
    });
    outcome(agent, failed.as_deref())
}

/// `agent`'s polled figures dropped: its polling is off.
fn forget(file: &Path, agent: &str) {
    if !read_object(file).contains_key(agent) {
        return;
    }
    let _ = change_object(file, |all| all.remove(agent));
}

/// `readings` (the sessions') with each polled agent's newer reading in its place; each polled
/// agent's failed poll, `{status, reason}`, by agent.
pub fn overlay(
    readings: &mut Map<String, Value>,
    file: &Path,
    agents: &[&str],
) -> Map<String, Value> {
    let polled = read_object(file);
    let mut failed = Map::new();
    for agent in agents {
        let Some(state) = polled.get(*agent) else {
            continue;
        };
        if let Some(status) = state.get("status") {
            failed.insert(
                (*agent).into(),
                json!({"status": status, "reason": state["reason"]}),
            );
        }
        let at = |r: &Value| r["at"].as_str().and_then(crate::shared::schema::iso_ms);
        let session = readings.get(*agent).filter(|r| r.get("limits").is_some());
        let newer = state.get("limits").is_some() && session.is_none_or(|s| at(state) >= at(s));
        if newer {
            let mut reading = json!({});
            copy_keys(state, &mut reading, &READING);
            readings.insert((*agent).into(), reading);
        } else if session.is_none()
            && let Some(status) = state.get("status")
        {
            readings.insert(
                (*agent).into(),
                json!({"status": status, "reason": state["reason"], "at": state["triedAt"]}),
            );
        }
    }
    failed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_keeps_the_numbers_and_backs_off_and_a_401_holds() {
        let now = crate::shared::schema::iso_ms("2026-12-15T10:00:00.000Z").unwrap();
        let good = after(
            None,
            Ok(json!({"limits": [{"label": "Current session", "kind": "5h", "percent": 9}]})),
            now,
        );
        assert_eq!(good["source"], "poll");
        assert!(not_due(Some(&good), now + 60_000).is_some());
        assert!(not_due(Some(&good), now + FRESH_MS).is_none());
        let failed = after(
            Some(&good),
            Err(("unavailable", "Anthropic answered 500".into())),
            now,
        );
        assert_eq!(failed["limits"], good["limits"]);
        assert_eq!(failed["failures"], 1);
        assert_eq!(failed["retryAt"], "2026-12-15T10:15:00.000Z");
        let again = after(Some(&failed), Err(("unavailable", "x".into())), now);
        assert_eq!(again["retryAt"], "2026-12-15T10:30:00.000Z");
        assert_eq!(
            not_due(Some(&again), now + 20 * 60_000),
            Some("backing off after a failed read")
        );
        let out = after(
            Some(&good),
            Err(("not-signed-in", "Not signed in".into())),
            now,
        );
        assert_eq!(out["held"], true);
        assert_eq!(
            not_due(Some(&out), now + 10 * 3_600_000),
            Some("Not signed in; refresh to try again")
        );
    }

    #[test]
    fn the_newer_reading_wins_and_a_failure_is_said() {
        let file = std::env::temp_dir()
            .join(format!(
                "mesa-polled-{}",
                crate::shared::state::uuid().unwrap_or_default()
            ))
            .join("usage-polled.json");
        let polled = json!({"claude": {"at": "2026-12-15T10:00:00.000Z", "source": "poll", "limits": [{"percent": 50}], "triedAt": "2026-12-15T10:20:00.000Z", "status": "unavailable", "reason": "Anthropic answered 500", "failures": 1},
            "codex": {"triedAt": "2026-12-15T10:20:00.000Z", "status": "not-signed-in", "reason": "Not signed in", "held": true}});
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, polled.to_string()).unwrap();
        let mut readings = json!({"claude": {"at": "2026-12-15T10:10:00.000Z", "source": "/usage", "limits": [{"percent": 55}]}}).as_object().unwrap().clone();
        let failed = overlay(&mut readings, &file, &AGENTS);
        assert_eq!(readings["claude"]["source"], "/usage");
        assert_eq!(failed["claude"]["reason"], "Anthropic answered 500");
        assert_eq!(readings["codex"]["status"], "not-signed-in");
        let mut older =
            json!({"claude": {"at": "2026-12-15T09:00:00.000Z", "source": "/usage", "limits": []}})
                .as_object()
                .unwrap()
                .clone();
        overlay(&mut older, &file, &["claude"]);
        assert_eq!(older["claude"]["source"], "poll");
        assert!(older["claude"].get("status").is_none());
        forget(&file, "claude");
        assert!(!read_object(&file).contains_key("claude"));
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}
