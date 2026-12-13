//! `mesa hook tmux <event> <project> <window>`, run by the pane-died hook Mesa sets on its tmux
//! server (sessions/end/end-signals.ts `tmuxEvent` over end/pane-died.ts `recordPaneDied`): the
//! agent in a Mesa window exited, so its record says so, its receipt is marked (markExited), and
//! what was queued after it starts, or a skill run ends (endRun). Settled before anything is
//! written: a queued session to start, or a run's end run_end.rs leaves, is the original's.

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
    let pane = crate::tmux::find_window(call, &found)?;
    if pane.as_ref().is_some_and(|p| p["dead"] != true) {
        return none();
    }
    if crate::hook_due::queued_after(dir, id)? {
        return None;
    }
    // A skill run ends (endRun) and finishes its receipt; another session's receipt not yet ended
    // is marked (markExited).
    let run = match found["kind"] == "run" {
        true => Some(crate::run_end::settle(
            call,
            &found,
            &pane_exit(pane.as_ref()),
        )?),
        false => None,
    };
    let opening = crate::session_receipt::opening(call, id)?
        .filter(|o| run.is_some() || o.receipt.fields.get("ended").is_none());
    let ending = Ending {
        call,
        dir,
        id,
        pane: pane.as_ref(),
        run: run.as_ref(),
        opening: opening.as_ref(),
    };
    // The vault lock is taken before the record is written, so that a held one leaves
    // everything to the original.
    match &opening {
        Some(o) => crate::session_receipt::under_vault_lock(&o.vault, || exit(&ending))?,
        None => exit(&ending),
    }
}

/// What an exit writes, settled.
struct Ending<'a> {
    call: &'a Call,
    dir: &'a Path,
    id: &'a str,
    pane: Option<&'a Value>,
    run: Option<&'a crate::run_end::Run>,
    opening: Option<&'a crate::session_receipt::Opening>,
}

/// format.ts `paneExit`: a dead pane's status and signal.
fn pane_exit(pane: Option<&Value>) -> Value {
    let mut exit = json!({});
    if let Some(p) = pane.filter(|p| p["dead"] == true) {
        for (from, to) in [("deadStatus", "status"), ("deadSignal", "signal")] {
            if let Some(v) = p.get(from) {
                exit[to] = v.clone();
            }
        }
    }
    exit
}

/// Records the exit on the record and, when it was this call's, ends the run or marks the
/// receipt ended (finishExit).
fn exit(e: &Ending) -> Option<ExitCode> {
    let (json, dir, id, pane) = (e.call.json, e.dir, e.id, e.pane);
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
        let exit = pane_exit(Some(p));
        for (key, value) in exit.as_object()? {
            exited[key] = value.clone();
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
            // Best effort and silent: tmux drops what its hook prints.
            if let Some(run) = e.run {
                let _ = crate::run_end::finish(run, e.call, dir, &record, pane, e.opening);
            } else if let Some(o) = e.opening {
                let (status, outputs) = crate::session_receipt::end_of(&record);
                let at = record["lastState"]["at"].as_str()?;
                let _ = crate::session_receipt::update(o, at, status, None, outputs);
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
