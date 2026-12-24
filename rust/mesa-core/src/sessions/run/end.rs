//! How a skill run ends (sessions/run/end.ts `awaitRun` and `endRun`, land.ts `finishRun`,
//! index.ts `runSkill`'s tail): the wait looks at its pane every second until its agent exits or
//! the timeout closes its window; its result is read from its files, its record ended (done or
//! failed, with its exit), its window and input removed, a streamed output cut to its result line,
//! its receipt finished; then `mesa run`'s answer. tmux's pane-died hook ends a run whose wait is
//! gone the same way (sessions/end/pane_died.rs, through `end`).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::reading::run_result::Exit;
use crate::cli::dispatch::Call;
use crate::sessions::start::launch::Ctx;

/// How often the wait looks at the run's pane.
const POLL_MS: u64 = 1000;

type Record = Map<String, Value>;

/// The record's window as tmux lists it: its row, or none when it is gone.
fn pane(ctx: &Ctx, r: &Record) -> Option<Value> {
    let project = r["tmux"]["session"].as_str()?;
    let window = r["tmux"]["window"].as_str()?;
    match crate::sessions::window::tmux::list_windows(&ctx.socket, Some(project))? {
        crate::sessions::window::tmux::Listed::Rows(rows) => {
            rows.into_iter().find(|w| w["window"] == window)
        }
        crate::sessions::window::tmux::Listed::Missing => None,
    }
}

/// A run as its start left it: its record, the override that let it through, its receipt (to be
/// finished at its end) and its warning.
pub struct Started<'a> {
    pub record: Record,
    pub how: Option<&'a str>,
    pub receipt: Value,
    pub warning: Option<String>,
    pub opening: Option<crate::sessions::end::receipt::Opening>,
}

/// `awaitRun` then runSkill's answer: the result, ok or not, with the receipt and warning;
/// past the timeout the window is closed, the run failed, and the answer core's timeout error.
pub fn wait_and_say(
    call: &Call,
    ctx: &Ctx,
    runs: &str,
    started: Started,
    timeout: u64,
) -> Option<ExitCode> {
    let data = match wait(call, ctx, runs, started, timeout) {
        Ok(data) => data,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let r = &data;
    let ok = r["ok"] == true;
    let shown = |k: &str| crate::shared::formats::js_json::lossy(&r[k]);
    let said = if ok {
        "done".to_owned()
    } else {
        format!("failed ({})", shown("reason").unwrap_or("undefined".into()))
    };
    // Math.round: half up, a whole number as it is.
    let ms = crate::shared::formats::js_json::num(&r["durationMs"]).unwrap_or(0.0) / 1000.0;
    let seconds = if ms.fract() == 0.0 {
        ms
    } else {
        (ms + 0.5).floor()
    };
    let price = r
        .get("costUsd")
        .and_then(crate::shared::formats::js_json::num)
        .map(|c| {
            format!(
                " (list price {})",
                crate::shared::formats::js_json::usd(c, Some(4))
            )
        })
        .unwrap_or_default();
    let about = format!(
        "{said}: session {}, agent session {}, {}{price}",
        r["session"].as_str().unwrap_or_default(),
        shown("agentSessionId").unwrap_or_default(),
        crate::sessions::board::table::duration(seconds)
    );
    let output = shown("output").unwrap_or_default();
    let mut text = if output.is_empty() {
        about
    } else {
        format!("{output}\n{about}")
    };
    if let Some(w) = r.get("warning").and_then(Value::as_str) {
        text = format!("{text}\nwarning: {w}");
    }
    let code = crate::cli::output::say_data(call.json, &Value::Object(data.clone()), &text);
    Some(if ok { code } else { ExitCode::from(1) })
}

/// `awaitRun` and runSkill's outcome: the session, its result and override, receipt and warning;
/// past the timeout the window is closed, the run failed, and core's timeout error.
pub fn wait(
    call: &Call,
    ctx: &Ctx,
    runs: &str,
    started: Started,
    timeout: u64,
) -> Result<Map<String, Value>, crate::cli::output::Failure> {
    let Started {
        record: run,
        how,
        receipt,
        warning,
        opening,
    } = started;
    let end = |r: Record, pane: Option<&Value>, killed: Option<&str>| {
        end(ctx, runs, r, pane, killed, opening.as_ref(), false)
    };
    let id = run["id"].as_str().unwrap_or_default().to_owned();
    let dir = Path::new(&ctx.sessions).to_path_buf();
    let current = || {
        crate::sessions::record::store::get(&dir, &id).ok_or_else(|| {
            let message = format!("session {id}'s record does not read");
            crate::cli::output::Failure::new("invalid_config", message)
        })
    };
    let unended = || {
        let message = format!("could not record the end of run {id}");
        crate::cli::output::Failure::internal(message)
    };
    let mut waited = 0;
    let finished = loop {
        let now = current()?;
        // A hook may have ended it already: its record keeps how it exited.
        if now.get("endedAt").is_some() && waited == 0 {
            break Some(end(now, None, None).ok_or_else(unended)?);
        }
        let row = pane(ctx, &now);
        if row.as_ref().is_none_or(|p| p["dead"] == true) {
            break Some(end(current()?, row.as_ref(), None).ok_or_else(unended)?);
        }
        if waited >= timeout * 1000 {
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
        waited += POLL_MS;
    };
    let mut queued = None;
    let finished = match finished {
        Some(f) => f,
        None => {
            let killed = format!("timed out after {timeout} s");
            let f = end(current()?, None, Some(&killed)).ok_or_else(unended)?;
            // A timeout commits the failed end before its error: its queue still starts.
            queued = start_after(call, ctx, &id);
            if f.result["ok"] != true {
                let goal = run.get("goal").and_then(Value::as_str).unwrap_or_default();
                let message = format!(
                    "session {id} ran {goal} past its {timeout} s timeout: its window was closed and the session marked failed"
                );
                let failure = crate::cli::output::Failure::new("timeout", message);
                return Err(failure.with(json!({"session": id})));
            }
            f
        }
    };
    let warning = crate::sessions::start::launch::join_warnings(warning, finished.warning);
    let warning = crate::sessions::start::launch::join_warnings(
        warning,
        queued.or_else(|| start_after(call, ctx, &id)),
    );
    let mut data = Map::new();
    data.insert("session".into(), json!(id));
    for (k, v) in &finished.result {
        data.insert(k.clone(), v.clone());
    }
    if let Some(how) = how {
        data.insert("override".into(), json!(how));
    }
    data.insert("receipt".into(), finished.receipt.unwrap_or(receipt));
    if let Some(w) = &warning {
        data.insert("warning".into(), json!(w));
    }
    Ok(data)
}

/// runSkill's `stopped` once the run is over: what was queued after it started, its warning.
pub fn start_after(call: &Call, ctx: &Ctx, id: &str) -> Option<String> {
    if !crate::hooks::due::queued_after(Path::new(&ctx.sessions), id)? {
        return None;
    }
    let due = crate::sessions::start::queue::start::plan(call, ctx, id)?;
    crate::sessions::start::queue::start::start(call, ctx, due).1
}

/// How a run ended: its result, the receipt its output landed with, and what could not be recorded.
pub struct Ended {
    pub result: Map<String, Value>,
    pub receipt: Option<Value>,
    pub warning: Option<String>,
}

/// `endRun`: the result read from its files and how it exited (the dead `pane`, else the exit
/// its record keeps), not ok with `killed` as the reason when Mesa killed it; its record ended,
/// its window closed and its input removed, the result read again from the winning record, a
/// streamed output cut to its result line, then its end recorded (`opening`, under the vault lock
/// unless the caller `locked` it).
pub fn end(
    ctx: &Ctx,
    runs: &str,
    run: Record,
    pane: Option<&Value>,
    killed: Option<&str>,
    opening: Option<&crate::sessions::end::receipt::Opening>,
    locked: bool,
) -> Option<Ended> {
    let id = run["id"].as_str()?.to_owned();
    let exited = |r: &Record| {
        r.get("events")
            .and_then(Value::as_array)
            .and_then(|e| e.iter().find(|e| e["type"] == "exited"))
            .map(Exit::of_event)
    };
    let exit = match pane {
        Some(p) if p["dead"] == true => Some(Exit::of_pane(p)),
        _ => exited(&run),
    };
    let at = run
        .get("endedAt")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(crate::shared::state::now_iso);
    let mut result =
        crate::agents::reading::run_result::run_result(runs, &ctx.logs, &run, exit.as_ref(), &at);
    if let Some(k) = killed {
        result.insert("ok".into(), json!(false));
        result.insert("reason".into(), json!(k));
    }
    let dir = Path::new(&ctx.sessions);
    let ended = crate::sessions::record::store::edit(dir, &id, |r| {
        if r.get("endedAt").is_some() {
            return true;
        }
        let ok = result["ok"] == true;
        r.insert("endedAt".into(), json!(at));
        let asid = &result["agentSessionId"];
        if crate::shared::formats::js_json::units(asid).is_some_and(|a| !a.is_empty()) {
            r.insert("agentSessionId".into(), asid.clone());
        }
        if !ok {
            let reason = Some(&result["reason"])
                .filter(|v| crate::shared::formats::js_json::units(v).is_some());
            r.insert(
                "runFailure".into(),
                reason.cloned().unwrap_or(json!("run failed")),
            );
        }
        let state = if ok { "done" } else { "failed" };
        r.insert(
            "lastState".into(),
            json!({"state": state, "confidence": 1, "at": at, "source": "mesa"}),
        );
        if let Some(e) = &exit
            && exited(r).is_none()
        {
            let mut event = Map::new();
            event.insert("type".into(), json!("exited"));
            event.insert("at".into(), json!(at));
            if let Some(s) = e.status {
                event.insert("status".into(), json!(s));
            }
            if let Some(s) = &e.signal {
                event.insert("signal".into(), json!(s));
            }
            if let Some(Value::Array(events)) = r.get_mut("events") {
                events.push(Value::Object(event));
            }
        }
        true
    })?;
    // killIfThere: a window already gone is the goal.
    let target = format!(
        "={}:={}",
        run["tmux"]["session"].as_str()?,
        run["tmux"]["window"].as_str()?
    );
    let _ = crate::sessions::window::tmux::call(&ctx.socket, &["kill-window", "-t", &target]);
    let _ = std::fs::remove_file(crate::agents::reading::run_result::input_file(runs, &id));
    let ended_at = ended
        .get("endedAt")
        .and_then(Value::as_str)
        .unwrap_or(&at)
        .to_owned();
    let winner = exited(&ended).or(exit);
    let mut last = crate::agents::reading::run_result::run_result(
        runs,
        &ctx.logs,
        &ended,
        winner.as_ref(),
        &ended_at,
    );
    if let Some(failure) = ended.get("runFailure") {
        last.insert("ok".into(), json!(false));
        last.insert("reason".into(), failure.clone());
    }
    if run["agent"] == "claude" {
        crate::agents::reading::run_result::compact(runs, &id);
    }
    Some(crate::sessions::run::land::finish(
        ctx, runs, &ended, last, opening, locked,
    ))
}
