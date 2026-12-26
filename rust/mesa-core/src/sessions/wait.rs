//! `mesa wait` (sessions/service/wait.ts `wait`): blocks until each session (with --any, one)
//! is idle, waiting on a person, or over, from one board look and then only their hook event
//! logs and records; past --timeout, the states so far and exit 1.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};

const POLL_MS: u64 = 1_000;
const DEFAULT_TIMEOUT_S: u64 = 1_800;

/// states.ts BUSY_STATES.
fn busy(state: &str) -> bool {
    state == "working" || state == "queued"
}

/// `scanHookEvents`: each complete line from `offset` that is an event; the offset after them.
fn scan(file: &Path, offset: u64, seen: &mut Vec<Value>) -> u64 {
    let Ok(bytes) = std::fs::read(file) else {
        return offset;
    };
    let size = bytes.len() as u64;
    let start = if offset <= size { offset } else { 0 } as usize;
    let Some(last) = bytes[start..].iter().rposition(|b| *b == b'\n') else {
        return start as u64;
    };
    for line in bytes[start..start + last].split(|b| *b == b'\n') {
        let line = String::from_utf8_lossy(line);
        if let Some(Some(Value::Object(e))) = crate::shared::formats::js_json::parse(&line)
            && e.get("event").is_some_and(Value::is_string)
            && e.get("at").is_some_and(Value::is_string)
        {
            seen.push(Value::Object(e));
        }
    }
    (start + last + 1) as u64
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    if let Some(code) = crate::sessions::record::lookups::whole_flag(call, "timeout") {
        return Some(code);
    }
    let mut wanted: Vec<String> = Vec::new();
    for id in call.rest("ids") {
        if !wanted.contains(id) {
            wanted.push(id.clone());
        }
    }
    if wanted.is_empty() {
        return Some(usage_error(json, "name a session to wait for"));
    }
    for id in &wanted {
        if let Some(code) = crate::sessions::record::lookups::session(call, id) {
            return Some(code);
        }
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let mut records: Vec<Value> = Vec::new();
    for id in &wanted {
        // store.get: a record that does not read is core's error.
        let Some(record) = crate::sessions::record::store::get(dir, id) else {
            let message = format!("session {id}'s record does not read");
            return Some(fail(json, "invalid_config", &message));
        };
        records.push(Value::Object(record));
    }
    // whole_flag checked it above.
    let timeout = call
        .values
        .value("timeout")
        .and_then(crate::sessions::record::lookups::whole)
        .unwrap_or(DEFAULT_TIMEOUT_S);
    if timeout == 0 {
        return Some(usage_error(
            json,
            "--timeout takes a number of seconds above 0",
        ));
    }
    let start = crate::shared::state::now_ms();
    let start_iso = crate::shared::state::iso(start);
    let events = crate::profile::context::path_of(call, "events");
    let log = |id: &str| Path::new(&events).join(format!("{id}.jsonl"));
    let mut offsets: Vec<u64> = wanted
        .iter()
        .map(|id| std::fs::metadata(log(id)).map_or(0, |m| m.len()))
        .collect();
    // Each session's last state hook before this, which the rollout may still settle.
    let known: Vec<Option<Value>> = wanted
        .iter()
        .zip(&records)
        .map(|(id, r)| {
            let logged = crate::hooks::signals::read(Path::new(&events), id)?;
            crate::hooks::signals::state_event(r["agent"].as_str()?, &logged)?.cloned()
        })
        .collect();
    let rows = match crate::sessions::board::list::empty(call) {
        Some(()) => Vec::new(),
        None => match crate::sessions::board::look::rows(call, "board") {
            Some(Ok(rows)) => rows,
            Some(Err(failed)) => return Some(failed.print(call.json)),
            None => return Some(fail(json, "internal", "the board does not read")),
        },
    };
    let mut states: Vec<String> = wanted
        .iter()
        .zip(&records)
        .map(|(id, r)| {
            let row = rows.iter().find(|row| row["id"] == id.as_str());
            let state = row.map_or(&r["lastState"]["state"], |row| &row["lastState"]["state"]);
            state.as_str().unwrap_or("working").to_owned()
        })
        .collect();
    let mut seen: Vec<Vec<Value>> = vec![Vec::new(); wanted.len()];
    let any = call.values.given("any");
    let done = |states: &[String]| {
        if any {
            states.iter().any(|s| !busy(s))
        } else {
            states.iter().all(|s| !busy(s))
        }
    };
    let mut timed_out = false;
    while !done(&states) {
        if crate::shared::state::now_ms() - start >= (timeout as i64) * 1000 {
            timed_out = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
        let now_ms = crate::shared::state::now_ms();
        for (i, id) in wanted.iter().enumerate() {
            let Some(Ok(Some(record))) = crate::sessions::record::store::find(dir, id) else {
                continue;
            };
            let r = Value::Object(record);
            let state = r["lastState"]["state"].as_str().unwrap_or_default();
            let over = crate::shared::formats::js_json::truthy(&r["endedAt"])
                || matches!(state, "done" | "failed" | "stopped");
            let agent = r["agent"].as_str().unwrap_or_default();
            states[i] = if over {
                if busy(state) {
                    "done".into()
                } else {
                    state.to_owned()
                }
            } else if agent == "terminal" || agent == "antigravity" && r["view"] != "structured" {
                // Its pane says what no hook of Antigravity's does, and the board reads it.
                if r["lastState"]["at"].as_str().unwrap_or_default() > start_iso.as_str() {
                    state.to_owned()
                } else {
                    states[i].clone()
                }
            } else {
                offsets[i] = scan(&log(id), offsets[i], &mut seen[i]);
                seen[i].sort_by(|a, b| {
                    let at = |e: &Value| e["at"].as_str().unwrap_or_default().to_owned();
                    crate::shared::text::collate::locale_cmp(&at(a), &at(b))
                });
                let latest = crate::hooks::signals::state_event(agent, &seen[i]).flatten();
                // A Codex turn that ends in an error, or a Claude one interrupted, fires no hook; the
                // agent's own record says it is over.
                let moved_on = latest
                    .or(known[i].as_ref())
                    .and_then(|e| crate::sessions::board::moved_on(&r, e, now_ms, None));
                let hooked = latest.and_then(|e| crate::hooks::signals::hook_state(agent, e)?);
                match moved_on.map(|(state, ..)| state).or(hooked) {
                    Some(s) => s.to_owned(),
                    None => states[i].clone(),
                }
            };
        }
    }
    let sessions: Vec<Value> = wanted
        .iter()
        .zip(&states)
        .map(|(id, state)| json!({"id": id, "state": state}))
        .collect();
    let mut lines: Vec<String> = wanted
        .iter()
        .zip(&states)
        .map(|(id, s)| format!("{id} {s}"))
        .collect();
    let mut data = json!({"sessions": sessions});
    if timed_out {
        data["timeout"] = json!(true);
        lines.push("timeout: still working".into());
        let _ = say_data(json, &data, &lines.join("\n"));
        return Some(ExitCode::from(1));
    }
    Some(say_data(json, &data, &lines.join("\n")))
}
