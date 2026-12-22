//! `mesa hook tmux <event> <project> <window>`, run by the pane-died hook Mesa sets on its tmux
//! server (sessions/end/end-signals.ts `tmuxEvent` over end/pane-died.ts `recordPaneDied`): the
//! agent in a Mesa window exited, so its record says so, its receipt is marked (markExited), and
//! a skill run ends (endRun), then what was queued after it starts (sessions/start/queue_start.rs). Settled before
//! anything is written: a queued start sessions/start/force_start.rs leaves, or a run's end sessions/run/end.rs leaves, is
//! the original's.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;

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
    if call.arg("event") != "pane-died" {
        return none();
    }
    let (project, window) = (call.arg("project"), call.arg("window"));
    let Some(id) = id_of_window(window) else {
        return none();
    };
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let file = dir.join(format!("{id}.json"));
    let found = match crate::sessions::record::store::find(dir, id) {
        Some(Ok(Some(r))) => Value::Object(r),
        Some(Ok(None)) => return none(),
        // A record that is there and does not read: what core's find throws.
        _ => return Some(crate::profile::fresh::unread(&file).answer(json)),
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
    let Some(pane) = crate::sessions::window::tmux::find_window(call, &found) else {
        let message = "tmux did not answer within 5 s";
        return Some(crate::cli::output::fail(json, "tmux_unavailable", message));
    };
    if pane.as_ref().is_some_and(|p| p["dead"] != true) {
        return none();
    }
    let queue = if crate::hooks::due::queued_after(dir, id)? {
        let config = match crate::profile::config::loaded(call) {
            Ok(config) => config,
            Err(code) => return Some(code),
        };
        let ctx = crate::sessions::start::launch::Ctx::new(call, config)?;
        let due = crate::sessions::start::queue_start::plan(call, &ctx, id)?;
        Some((ctx, due))
    } else {
        None
    };
    // A skill run ends (endRun) and finishes its receipt; another session's receipt not yet ended
    // is marked (markExited).
    let run = match found["kind"] == "run" {
        true => Some(settle(call, &found, pane.as_ref())?),
        false => None,
    };
    let opening = crate::sessions::end::receipt::opening(call, id)?
        .filter(|o| run.is_some() || o.receipt.fields.get("ended").is_none());
    let ending = Ending {
        dir,
        id,
        pane: pane.as_ref(),
        run: run.as_ref(),
        opening: opening.as_ref(),
        wrote: std::cell::Cell::new(false),
        source: "tmux-hook",
    };
    // The vault lock is taken before the record is written; a record gone since it was read,
    // or its lock held past the wait, is core's error.
    let exited = || exit(&ending).ok_or_else(|| crate::profile::fresh::unchanged(&file));
    let recorded = match &opening {
        Some(o) => crate::vault::daily::vault_lock(&o.vault, exited),
        None => exited(),
    };
    let recorded = match recorded {
        Ok(recorded) => recorded,
        Err(failure) => return Some(failure.answer(json)),
    };
    let data = match recorded {
        true => json!({"recorded": true, "session": id}),
        false => json!({"recorded": false, "session": null}),
    };
    let code = say_data(json, &data, "");
    // startAfter, once this call recorded the exit; tmux drops what its hook prints.
    if let Some((ctx, due)) = queue.filter(|_| ending.wrote.get()) {
        crate::sessions::start::queue_start::start(call, &ctx, due);
    }
    Some(code)
}

/// What a skill run's end (endRun) needs, settled before the hook writes anything.
struct Run {
    ctx: crate::sessions::start::launch::Ctx,
    runs: String,
}

/// A run whose wait is gone: `None` when its output lands in the vault (a note or a Vault
/// capture, finishRun's), the original's to write.
fn settle(call: &Call, run: &Value, pane: Option<&Value>) -> Option<Run> {
    let config = crate::profile::config::loaded(call).ok()?;
    let ctx = crate::sessions::start::launch::Ctx::new(call, config)?;
    let runs = crate::profile::context::path_of(call, "runs");
    let exit = pane
        .filter(|p| p["dead"] == true)
        .map(crate::agents::run_result::Exit::of_pane);
    let read = crate::agents::run_result::run_result(
        &runs,
        &ctx.logs,
        run.as_object()?,
        exit.as_ref(),
        &crate::shared::state::now_iso(),
    );
    // skillOfRun, then finishRun's landings: a note (skills/landing.rs) when this port reads its vault.
    let run = run.as_object()?;
    let skill = crate::sessions::run::land::skill_of(run);
    let text = |k: &str| run.get(k).and_then(Value::as_str);
    if skill == Some("vault-capture") && text("about").is_some_and(|a| !a.is_empty()) {
        crate::vault::capture::land::ready(ctx.config["vault"].as_str()?)?;
    }
    if read["ok"] == true
        && let Some((_, path)) = skill
            .and_then(|s| crate::skills::landing::landing_of(s, text("about"), text("project")))
    {
        crate::skills::landing::ready(ctx.config["vault"].as_str()?, &path)?;
    }
    Some(Run { ctx, runs })
}

/// What an exit writes, settled.
struct Ending<'a> {
    dir: &'a Path,
    id: &'a str,
    pane: Option<&'a Value>,
    run: Option<&'a Run>,
    opening: Option<&'a crate::sessions::end::receipt::Opening>,
    /// Whether this call recorded the exit.
    wrote: std::cell::Cell<bool>,
    /// Who saw it: tmux's hook, or a look at the board (`tmux`).
    source: &'static str,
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
/// receipt ended (finishExit): whether this call recorded it.
fn exit(e: &Ending) -> Option<bool> {
    let (dir, id, pane) = (e.dir, e.id, e.pane);
    let at = crate::shared::state::now_iso();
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
    let last = json!({"state": state, "confidence": 0.85, "at": at, "source": e.source});
    let mut wrote = false;
    let updated = crate::sessions::record::store::update(dir, id, |current| {
        let current = Value::Object(current.clone());
        if recorded(&current) {
            return Vec::new();
        }
        wrote = true;
        let mut events = current["events"].as_array().cloned().unwrap_or_default();
        events.push(exited);
        let mut patch: crate::sessions::record::store::Patch = vec![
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
            e.wrote.set(true);
            // Best effort and silent: tmux drops what its hook prints.
            if let Some(run) = e.run {
                let (ctx, runs) = (&run.ctx, &run.runs);
                let _ = crate::sessions::run::end::end(
                    ctx,
                    runs,
                    record.clone(),
                    pane,
                    None,
                    e.opening,
                    true,
                );
            } else if let Some(o) = e.opening {
                let (status, outputs) = crate::sessions::end::receipt::end_of(&record);
                // The patch above set lastState.at.
                let at = record["lastState"]["at"].as_str().unwrap_or_default();
                let _ = crate::sessions::end::receipt::update(o, at, status, None, outputs);
            }
            Some(true)
        }
        Some(Ok(_)) => Some(false),
        // Gone since it was read, or its lock held past the wait: core's error, the original's words.
        _ => None,
    }
}

/// end-signals.ts `board`'s reconcile of a row its look found over: the exit recorded as a look
/// sees it (recordPaneDied with source `tmux`), then finishExit of the exit recorded now or before
/// (a run ended, a receipt marked). `Some(true)` when this call recorded it; `None` when the
/// record does not read.
pub(crate) fn board_exit(call: &Call, row: &Value) -> Option<bool> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let (project, window) = (
        row["tmux"]["session"].as_str()?,
        row["tmux"]["window"].as_str()?,
    );
    let found = match id_of_window(window) {
        Some(id) => crate::sessions::record::store::find(dir, id)?
            .ok()?
            .map(Value::Object),
        None => None,
    };
    let mut pane = None;
    let mut recorded_now = false;
    if let Some(found) = found.filter(|f| {
        f["tmux"]["window"] == window
            && (f["tmux"]["session"] == project || project.starts_with("_view-"))
            && !recorded(f)
            && f["backgroundId"].as_str().is_none_or(str::is_empty)
    }) {
        pane = crate::sessions::window::tmux::find_window(call, &found)?;
        if pane.as_ref().is_none_or(|p| p["dead"] == true) {
            let id = found["id"].as_str()?;
            let ending = Ending {
                dir,
                id,
                pane: pane.as_ref(),
                run: None,
                opening: None,
                wrote: std::cell::Cell::new(false),
                source: "tmux",
            };
            recorded_now = exit(&ending)?;
        }
    }
    // finishExit: the signal may have saved the exit but missed its receipt.
    let id = row["id"].as_str()?;
    let exited = Value::Object(crate::sessions::record::store::find(dir, id)?.ok()??);
    let has_exit = exited["events"]
        .as_array()
        .is_some_and(|e| e.iter().any(|e| e["type"] == "exited"));
    if exited.get("endedAt").is_some() || !has_exit {
        return Some(recorded_now);
    }
    let run = exited["kind"] == "run";
    let opening = crate::sessions::end::receipt::opening(call, id)
        .flatten()
        .filter(|o| run || o.receipt.fields.get("ended").is_none());
    // Best effort, as a look's: a failed end is the next look's to try again.
    let _ = (|| {
        if run {
            let settled = settle(call, &exited, pane.as_ref())?;
            let (ctx, runs) = (&settled.ctx, &settled.runs);
            let record = exited.as_object()?.clone();
            crate::sessions::run::end::end(
                ctx,
                runs,
                record,
                pane.as_ref(),
                None,
                opening.as_ref(),
                false,
            )?;
        } else if let Some(o) = &opening {
            let (status, outputs) = crate::sessions::end::receipt::end_of(exited.as_object()?);
            let at = exited["lastState"]["at"].as_str()?;
            crate::vault::daily::under_lock(&o.vault, || {
                crate::sessions::end::receipt::update(o, at, status, None, outputs)
            })?;
        }
        Some(())
    })();
    Some(recorded_now)
}

/// window-name.ts `idOfWindow`: the Mesa session id in `<agent>-<id>`.
fn id_of_window(window: &str) -> Option<&str> {
    let (agent, id) = window.split_once('-')?;
    let ok = !agent.is_empty()
        && agent.bytes().all(|b| b.is_ascii_lowercase())
        && crate::profile::context::is_session_id(id);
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
