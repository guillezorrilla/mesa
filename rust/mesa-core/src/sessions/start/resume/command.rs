//! `mesa resume` (the CLI's commands/resume.ts over the service's `resume` and `restore`): one
//! session's conversation reopened as a new session (sessions/start/resume/mod.rs), or with --all every recoverable
//! one the board lists (--interrupted: only those a restart ended since the machine booted), a
//! bulk command that exits 2 when any failed. And `mesa workflow` (record/edits.ts
//! `setWorkflowStatus`), the label beside a session's agent state.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

/// lifecycle.ts SHUTDOWN_SIGNALS: what a shutdown sends every process, as tmux names it.
const SHUTDOWN_SIGNALS: [&str; 3] = ["term", "hup", "kill"];

pub fn resume(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let session = call.one("session");
    let all = call.values.given("all");
    if all == session.is_some() {
        return Some(usage_error(json, "name a session, or pass --all"));
    }
    if call.values.given("interrupted") && !all {
        return Some(usage_error(json, "--interrupted needs --all"));
    }
    if let Some(id) = session
        && let Some(code) = crate::sessions::record::lookups::session(call, id)
    {
        return Some(code);
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let Some(ctx) = crate::sessions::start::launch::Ctx::new(call, config) else {
        return Some(fail(
            json,
            "internal",
            "cannot find mesa's own path or HOME",
        ));
    };
    let one = |id: &str| -> Result<serde_json::Map<String, Value>, (&'static str, String)> {
        let dir = Path::new(&ctx.sessions);
        let old = crate::sessions::record::store::get(dir, id).ok_or_else(|| {
            (
                "invalid_config",
                format!("session {id}'s record does not read"),
            )
        })?;
        match crate::sessions::start::resume::resume(call, &ctx, &old) {
            Some(Ok((mut record, receipt, warning))) => {
                record.insert("receipt".into(), receipt);
                if let Some(w) = warning {
                    record.insert("warning".into(), json!(w));
                }
                Ok(record)
            }
            Some(Err((code, message))) => Err((code, message)),
            None => Err(("internal", format!("Could not resume session {id}"))),
        }
    };
    if let Some(id) = session {
        return Some(match one(id) {
            Ok(mut record) => {
                let id = record["id"].as_str().unwrap_or_default().to_owned();
                let text = match record.get("warning").and_then(Value::as_str) {
                    Some(w) => format!("{id}\nwarning: {w}"),
                    None => id,
                };
                if record.get("receipt").is_none() {
                    record.insert("receipt".into(), Value::Null);
                }
                say_data(json, &Value::Object(record), &text)
            }
            Err((code, message)) => fail(json, code, &message),
        });
    }
    let rows = match crate::sessions::board::look::rows(call, "board") {
        Some(Ok(rows)) => rows,
        Some(Err(failed)) => return Some(failed.print(json)),
        None => return Some(fail(json, "internal", "the board does not read")),
    };
    let booted = all
        .then(booted_at_ms)
        .flatten()
        .filter(|_| call.values.given("interrupted"));
    let mut items = Vec::new();
    let mut lines = Vec::new();
    let mut failed = false;
    for row in rows.iter().filter(|r| recoverable(r) && resumable(r)) {
        if call.values.given("interrupted") && !booted.is_some_and(|b| interrupted(row, b)) {
            continue;
        }
        let id = row["id"].as_str().unwrap_or_default();
        match one(id) {
            Ok(record) => {
                let new = record["id"].as_str().unwrap_or_default().to_owned();
                lines.push(format!("{id}: resumed as {new}"));
                items.push(json!({"id": id, "ok": true, "result": record}));
            }
            Err((code, message)) => {
                failed = true;
                lines.push(format!("{id}: {message}"));
                items.push(
                    json!({"id": id, "ok": false, "error": {"code": code, "message": message}}),
                );
            }
        }
    }
    let text = if lines.is_empty() {
        "nothing to restore".to_owned()
    } else {
        lines.join("\n")
    };
    let code = say_data(json, &json!({"items": items}), &text);
    Some(if failed { ExitCode::from(2) } else { code })
}

/// lifecycle.ts `exited`: not asleep, and not alive or seen done or failed.
fn exited(s: &Value) -> bool {
    let asleep = s["managed"] == true && truthy(&s["sleeping"]) && !truthy(&s["endedAt"]);
    let state = s["lastState"]["state"].as_str().unwrap_or_default();
    !asleep && (s["alive"] != true || matches!(state, "done" | "failed" | "stopped"))
}

/// lifecycle.ts `resumable`: a Mesa session whose agent exited, with a conversation, not resumed.
fn resumable(s: &Value) -> bool {
    s["managed"] == true
        && exited(s)
        && (truthy(&s["agentSessionId"]) || s["resumeEmpty"] == true)
        && !truthy(&s["resumedBy"])
}

/// lifecycle.ts `recoverable`: exited with no terminal, not ended, archived, resumed or queued.
fn recoverable(s: &Value) -> bool {
    s["managed"] == true
        && exited(s)
        && !truthy(&s["backgroundId"])
        && !truthy(&s["endedAt"])
        && !truthy(&s["archivedAt"])
        && !truthy(&s["resumedBy"])
        && s["lastState"]["state"] != "queued"
}

/// lifecycle.ts `interrupted`: its last exit a restart's, not an /exit or a crash.
fn interrupted(r: &Value, booted_ms: i64) -> bool {
    let Some(exit) = r["events"]
        .as_array()
        .and_then(|e| e.iter().rev().find(|e| e["type"] == "exited"))
    else {
        return false;
    };
    if exit.get("status").is_some_and(|s| !s.is_null()) {
        return false;
    }
    let since_boot = exit["at"]
        .as_str()
        .and_then(crate::shared::formats::schema::iso_ms)
        .is_some_and(|at| at >= booted_ms);
    match exit["signal"].as_str() {
        None => since_boot,
        Some(signal) => {
            let signal = signal.to_ascii_lowercase();
            let signal = signal.strip_prefix("sig").unwrap_or(&signal);
            !since_boot && SHUTDOWN_SIGNALS.contains(&signal)
        }
    }
}

/// When a Linux machine booted, from /proc/stat and the start of its first process in /proc/1/stat: a
/// container's own start, where the first gives the time of the machine under it. What is not before
/// `now` was counted twice, by a /proc that is the container's own.
fn booted_in(stat: &str, first: &str, now: i64) -> Option<i64> {
    let word = |text: &str, n: usize| text.split_whitespace().nth(n)?.parse::<i64>().ok();
    let machine = word(stat.lines().find(|l| l.starts_with("btime "))?, 1)? * 1000;
    // Field 22, after a name that may hold spaces; USER_HZ is 100 wherever Linux runs Mesa.
    let started = first.rsplit_once(')').and_then(|(_, rest)| word(rest, 19));
    let own = machine + started.unwrap_or(0) * 10;
    Some(if own <= now { own } else { machine })
}

/// When the machine booted (the entrypoint's `now - uptime()`), from `sysctl kern.boottime` on a Mac.
fn booted_at_ms() -> Option<i64> {
    if crate::shared::system::linux() {
        let read = |file: &str| std::fs::read_to_string(file).ok();
        let first = read("/proc/1/stat").unwrap_or_default();
        return booted_in(&read("/proc/stat")?, &first, crate::shared::state::now_ms());
    }
    let ran = crate::shared::process::run("sysctl", &["-n", "kern.boottime"], 5)?;
    let sec = ran.stdout.split("sec = ").nth(1)?;
    let sec: i64 = sec
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()?;
    Some(sec * 1000)
}

fn truthy(v: &Value) -> bool {
    crate::shared::formats::js_json::truthy(v)
}

/// `mesa workflow <session> <status>` past cli/checks.rs: the label set, or cleared with `clear`.
pub fn workflow(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let status = call.arg("status");
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(code);
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    let value = (status != "clear").then(|| json!(status));
    let written = crate::sessions::record::store::update(Path::new(&dir), id, |_| {
        vec![("workflowStatus", value.clone())]
    });
    let mut record = match written {
        Some(Ok(record)) => record,
        Some(Err(message)) => return Some(fail(json, "not_found", &message)),
        None => {
            let file = Path::new(&dir).join(format!("{id}.json"));
            return Some(crate::profile::fresh::unchanged(&file).answer(json));
        }
    };
    let label = record
        .get("workflowStatus")
        .and_then(Value::as_str)
        .unwrap_or("unassigned")
        .to_owned();
    record.insert("receipt".into(), Value::Null);
    let text = format!("session {id} workflow: {label}");
    Some(say_data(json, &Value::Object(record), &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_linux_machine_or_container_says_when_it_started() {
        let stat = "cpu  1 2 3\nbtime 1700000000\nprocesses 4\n";
        let first = |ticks: i64| {
            format!("1 (my init) S 0 1 1 0 -1 4194560 1 2 3 4 5 6 7 8 20 0 1 0 {ticks} 9 9")
        };
        let now = 1_700_009_000_000;
        assert_eq!(booted_in(stat, &first(3), now), Some(1_700_000_000_030));
        assert_eq!(
            booted_in(stat, &first(500_000), now),
            Some(1_700_005_000_000)
        );
        assert_eq!(
            booted_in(stat, &first(1_000_000), now),
            Some(1_700_000_000_000)
        );
        assert_eq!(booted_in(stat, "", now), Some(1_700_000_000_000));
        assert_eq!(booted_in("cpu 1\n", "", now), None);
    }

    #[test]
    fn a_restart_since_boot_or_a_shutdown_signal_before_it_is_an_interruption() {
        let exit = |extra: Value| {
            let mut e = json!({"type": "exited", "at": "2026-12-01T10:00:00.000Z"});
            e.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            json!({"events": [e]})
        };
        let at = crate::shared::formats::schema::iso_ms("2026-12-01T10:00:00.000Z").unwrap();
        assert!(interrupted(&exit(json!({})), at - 1));
        assert!(!interrupted(&exit(json!({})), at + 1));
        assert!(interrupted(&exit(json!({"signal": "SIGTERM"})), at + 1));
        assert!(!interrupted(&exit(json!({"signal": "SIGTERM"})), at - 1));
        assert!(!interrupted(&exit(json!({"status": 0})), at - 1));
    }
}
