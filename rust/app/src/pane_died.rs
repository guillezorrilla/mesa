//! `mesa hook tmux <event> <project> <window>`, run by the pane-died hook Mesa sets on its tmux
//! server (sessions/end/end-signals.ts `tmuxEvent` over end/pane-died.ts `recordPaneDied`): the
//! agent in a Mesa window exited, so its record says so, its receipt is marked (markExited), and
//! what was queued after it starts. Settled before anything is written: a skill run's end
//! (endRun), or a queued session to start, is the original's.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::say_data;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let none = || {
        Some(say_data(
            json,
            &json!({"recorded": false, "session": null}),
            "",
        ))
    };
    // Any other event, and any window that is no session's, is not Mesa's.
    if call.one("event")? != "pane-died" {
        return none();
    }
    let (project, window) = (call.one("project")?, call.one("window")?);
    let Some(id) = id_of_window(window) else {
        return none();
    };
    let dir = crate::profile::path(call, "sessions")?;
    let dir = Path::new(&dir);
    let found = match crate::records::find(dir, id)? {
        Ok(Some(r)) => Value::Object(r),
        Ok(None) => return none(),
        Err(()) => return None,
    };
    let ours = found["tmux"]["window"] == window;
    let shown = found["tmux"]["session"] == project || project.starts_with("_view-");
    // The pane is only a view while Claude's background process may still run.
    let background = found["backgroundId"]
        .as_str()
        .is_some_and(|b| !b.is_empty());
    if !ours || !shown || recorded(&found) || background {
        return none();
    }
    if found["kind"] == "run" {
        return None;
    }
    let pane = crate::tmux::find_window(call, &found)?;
    if pane.as_ref().is_some_and(|p| p["dead"] != true) {
        return none();
    }
    if crate::hook_due::queued_after(dir, id)? {
        return None;
    }
    // markExited: a receipt not yet ended is marked under the vault lock, taken before the record
    // is written so that a held one leaves everything to the original.
    let opening = crate::session_receipt::opening(call, id)?
        .filter(|o| o.receipt.fields.get("ended").is_none());
    match &opening {
        Some(o) => {
            crate::session_receipt::under_vault_lock(&o.vault.clone(), || {
                exit(json, dir, id, pane.as_ref(), opening.as_ref())
            })?
        }
        None => exit(json, dir, id, pane.as_ref(), None),
    }
}

/// Records the exit on the record and, when it was this call's, marks `opening` ended (markExited).
fn exit(
    json: bool,
    dir: &Path,
    id: &str,
    pane: Option<&Value>,
    opening: Option<&crate::session_receipt::Opening>,
) -> Option<ExitCode> {
    let none = || {
        Some(say_data(
            json,
            &json!({"recorded": false, "session": null}),
            "",
        ))
    };
    let at = crate::state::now_iso();
    let mut exited = json!({"type": "exited", "at": at});
    let mut state = "done";
    if let Some(p) = pane {
        if let Some(status) = p.get("deadStatus") {
            exited["status"] = status.clone();
        }
        if let Some(signal) = p.get("deadSignal") {
            exited["signal"] = signal.clone();
        }
        // exitState: a signal or a nonzero status failed.
        if p.get("deadSignal").is_some() || p["deadStatus"].as_i64().unwrap_or(0) != 0 {
            state = "failed";
        }
    }
    let last = json!({"state": state, "confidence": 0.85, "at": at, "source": "tmux-hook"});
    let mut wrote = false;
    let updated = crate::records::update(dir, id, |current| {
        let current = Value::Object(current.clone());
        if recorded(&current) {
            return Vec::new();
        }
        wrote = true;
        let mut events = current["events"].as_array().cloned().unwrap_or_default();
        events.push(exited);
        let mut patch: crate::records::Patch = vec![
            ("lastState", Some(last.clone())),
            ("events", Some(Value::Array(events))),
        ];
        if unread_on(&current, &last) {
            patch.push(("unread", Some(json!(true))));
        }
        patch
    });
    match updated {
        Some(Ok(record)) if wrote => {
            // Best effort and silent, as markExited is: tmux drops what its hook prints.
            if let Some(o) = opening {
                let (status, outputs) = crate::session_receipt::end_of(&record);
                let _ = crate::session_receipt::update(o, record["lastState"]["at"].as_str()?, status, outputs);
            }
            Some(say_data(
            json,
            &json!({"recorded": true, "session": id}),
            "",
        ))
        }
        Some(Ok(_)) => none(),
        // Gone since it was read, or its lock held past the wait: core's error, the original's words.
        _ => None,
    }
}

/// window-name.ts `idOfWindow`: the Mesa session id in `<agent>-<id>`.
fn id_of_window(window: &str) -> Option<&str> {
    let (agent, id) = window.split_once('-')?;
    let ok = !agent.is_empty()
        && agent.bytes().all(|b| b.is_ascii_lowercase())
        && crate::profile::is_session_id(id);
    ok.then_some(id)
}

/// Whether its exit is already known: stopped, quitting on purpose (a sleep, a switch), or exited.
fn recorded(r: &Value) -> bool {
    r.get("endedAt").is_some()
        || r.get("sleeping").is_some()
        || r.get("switching").is_some()
        || r["events"]
            .as_array()
            .is_some_and(|e| e.iter().any(|e| e["type"] == "exited"))
}

/// unread.ts `unreadOn`: an agent at work that finished (a plain terminal never turns unread).
fn unread_on(r: &Value, next: &Value) -> bool {
    let at_work = ["working", "waiting-permission", "waiting-question"];
    let finished = ["idle", "done", "failed"];
    let state = |v: &Value| v["state"].as_str().unwrap_or_default().to_owned();
    r["agent"] != "terminal"
        && at_work.contains(&state(&r["lastState"]).as_str())
        && finished.contains(&state(next).as_str())
}
