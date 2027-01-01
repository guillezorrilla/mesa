//! Ending a session's agent (sessions/end/stop.ts `stopSession` and `quitAgent`, end/sleep.ts
//! `sleepSession`): Escape, the quit command, up to 5 s, then its window closed. `mesa stop` of
//! a live session, the stop an archive makes first, and `mesa sleep`'s pass. A skill run is
//! ended as its run (endRun), a queued session cancelled, a Claude background process stopped,
//! and what was queued after a stopped session started.

use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::sessions::input::queue;
use crate::sessions::window::tmux::{Failed, found_window};
use crate::shared::formats::js_json::truthy;

const POLITE_WAIT_MS: u64 = 5000;
const POLL_MS: u64 = 250;
/// Lets a lone Escape land before more keys.
const ESCAPE_SETTLE_MS: u64 = 300;

/// Up to POLITE_WAIT_MS for the pane to die or vanish.
fn until_dead(call: &Call, r: &Value) -> Result<(), Failed> {
    let mut waited = 0;
    while waited < POLITE_WAIT_MS {
        if found_window(call, r)?.is_none_or(|p| p["dead"] == true) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(POLL_MS));
        waited += POLL_MS;
    }
    Ok(())
}

/// `quitAgent` of a session with no background process: `exited`, `killed` or `gone`. With
/// `keep_window` the window stays, its pane dead, for the next process (a view switch).
pub fn quit_agent(
    call: &Call,
    r: &Value,
    force: bool,
    keep_window: bool,
) -> Result<&'static str, Failed> {
    let socket = crate::sessions::window::tmux::socket(call)
        .ok_or_else(|| Failed::new("internal", "no profile"))?;
    let target = (
        r["tmux"]["session"].as_str().unwrap_or_default(),
        r["tmux"]["window"].as_str().unwrap_or_default(),
    );
    let first = found_window(call, r)?;
    // Before the end is written as Mesa's, after which only what is kept here says the mode.
    if let Some(record) = r.as_object() {
        crate::sessions::host::mode_kept::keep_from_screen(call, record);
    }
    if let Some(job) = r["backgroundId"].as_str() {
        crate::agents::claude::background::stopped(job)?;
        if first.is_some() {
            match crate::sessions::window::tmux::on_window(&socket, target, "kill-window", &[]) {
                Err(failed) if failed.code != "not_found" => return Err(failed),
                _ => {}
            }
        }
        return Ok("exited");
    }
    let Some(first) = first else {
        return Ok("gone");
    };
    // tmux 3.8 names no pid for a pane whose process exited.
    let ours = |w: &Value| w["panePid"].is_null() || w["panePid"] == first["panePid"];
    let agent = r["agent"].as_str().unwrap_or_default();
    if !force && first["dead"] != true && agent != "terminal" {
        // askToQuit: Escape first, as it dismisses a pending prompt the quit's Enter would answer.
        crate::sessions::window::tmux::on_window(&socket, target, "send-keys", &["Escape"])?;
        std::thread::sleep(Duration::from_millis(ESCAPE_SETTLE_MS));
        // A wake since then closed this agent's window and opened its own.
        if found_window(call, r)?.is_none_or(|w| !ours(&w)) {
            return Ok("gone");
        }
        let delay = crate::sessions::input::send::submit_delay(agent);
        match crate::sessions::window::tmux::send_text(&socket, target, "/exit", false, delay) {
            Ok(()) => until_dead(call, r)?,
            Err(failed) if failed.code == "agent_unavailable" => {}
            Err(failed) => return Err(failed),
        }
    }
    if keep_window {
        // Forced, its process was asked another way (a host's stop): it has the wait to go.
        if force {
            until_dead(call, r)?;
        }
        let left = found_window(call, r)?;
        if left.as_ref().is_some_and(|p| p["dead"] != true) {
            crate::sessions::window::tmux::end_pane(&socket, target)?;
        }
        return Ok(if left.is_none_or(|p| p["dead"] == true) {
            "exited"
        } else {
            "killed"
        });
    }
    // A wake during the wait opened a window of the same name, which is not this agent's.
    let last = found_window(call, r)?.filter(ours);
    if last.is_some() {
        // killIfThere: a window gone since is the goal.
        match crate::sessions::window::tmux::on_window(&socket, target, "kill-window", &[]) {
            Err(failed) if failed.code != "not_found" => return Err(failed),
            _ => {}
        }
    }
    Ok(if last.is_none_or(|p| p["dead"] == true) {
        "exited"
    } else {
        "killed"
    })
}

/// tmux asked about `r`'s window, before anything is stopped: why, when the lookup fails.
pub fn stoppable(call: &Call, r: &Value) -> Result<(), Failed> {
    found_window(call, r).map(|_| ())
}

/// A stop's record, its outcome, and its warnings.
pub type Stopped = (Map<String, Value>, &'static str, Option<String>);

/// The service's `stop` past `stoppable`: a queued session cancelled, a run ended as its run,
/// else `stopSession`; then what was queued after it started (a cancel hands its queue on). The
/// record, the outcome, and the warnings.
pub fn stop_session(call: &Call, dir: &Path, r: &Value, force: bool) -> Result<Stopped, Failed> {
    let id = r["id"].as_str().unwrap_or_default();
    if r["lastState"]["state"] == "queued" && !truthy(&r["endedAt"]) {
        return Ok((cancel_queued(dir, id)?, "cancelled", None));
    }
    let (record, outcome, warning) = if r["kind"] == "run" && !truthy(&r["endedAt"]) {
        end_run(call, r)?
    } else {
        let (record, outcome) = stop_live(call, dir, r, force)?;
        (record, outcome, None)
    };
    let queue = crate::profile::config::loaded(call)
        .ok()
        .and_then(|config| crate::sessions::start::launch::Ctx::new(call, config))
        .and_then(|ctx| crate::sessions::run::end::start_after(call, &ctx, id));
    Ok((
        record,
        outcome,
        crate::sessions::start::launch::join_warnings(warning, queue),
    ))
}

/// The stop of a run (lifecycle.ts): `endRun` with its pane, killed by `mesa stop` unless it had
/// exited.
fn end_run(call: &Call, r: &Value) -> Result<Stopped, Failed> {
    let id = r["id"].as_str().unwrap_or_default();
    let lost = || Failed::new("internal", format!("Could not stop session {id}"));
    let pane = found_window(call, r)?;
    let dead = pane.as_ref().is_some_and(|p| p["dead"] == true);
    let config = crate::profile::config::loaded(call).map_err(|_| lost())?;
    let ctx = crate::sessions::start::launch::Ctx::new(call, config).ok_or_else(lost)?;
    let runs = crate::profile::context::path_of(call, "runs");
    let opening = crate::sessions::end::receipt::opening(call, id).flatten();
    let killed = (!dead).then_some("stopped by mesa stop");
    let run = r.as_object().cloned().ok_or_else(lost)?;
    let ended = crate::sessions::run::end::end(
        &ctx,
        &runs,
        run,
        pane.as_ref(),
        killed,
        opening.as_ref(),
        false,
    )
    .ok_or_else(lost)?;
    let record =
        crate::sessions::record::store::get(Path::new(&ctx.sessions), id).ok_or_else(lost)?;
    Ok((
        record,
        if dead { "exited" } else { "killed" },
        ended.warning,
    ))
}

/// queue.ts `cancelQueued`: `stopped` and ended, so it never starts, under the dependency lock;
/// the sessions queued after it wait on what it waited on instead. A usage error while a signal
/// is starting it.
fn cancel_queued(dir: &Path, id: &str) -> Result<Map<String, Value>, Failed> {
    let lock = dir.join(".dependencies.lock");
    let now = crate::shared::state::now_ms();
    let at = crate::shared::state::iso(now);
    let startable = |r: &Map<String, Value>| {
        r["lastState"]["state"] == "queued"
            && r.get("pending").is_some_and(|p| {
                p.get("claimedAt").is_none_or(|c| {
                    c.as_str()
                        .and_then(crate::shared::formats::schema::iso_ms)
                        .is_some_and(|ms| now - ms >= 30_000)
                })
            })
    };
    let cancelled = crate::shared::state::locked_at(&lock, || {
        let mut starting = false;
        let cancelled = crate::sessions::record::store::edit(dir, id, |current| {
            if !startable(current) {
                starting = true;
                return false;
            }
            current.shift_remove("pending");
            current.shift_remove("agentSessionId");
            current.insert("endedAt".into(), json!(at));
            current.insert(
                "lastState".into(),
                json!({"state": "stopped", "confidence": 1, "at": at, "source": "mesa"}),
            );
            true
        });
        if starting {
            let message = format!("session {id} is starting; stop it once it runs");
            return Err(Failed::new("usage", message));
        }
        let cancelled = cancelled.ok_or_else(|| {
            Failed::new(
                "invalid_config",
                format!("session {id}'s record does not read"),
            )
        })?;
        let after = cancelled.get("after").cloned();
        let waits = |r: &Map<String, Value>| {
            r.get("after").is_some_and(|a| a == id) && r["lastState"]["state"] == "queued"
        };
        let records = crate::sessions::record::store::readable(dir).unwrap_or_default();
        for next in records.iter().filter(|r| waits(r)) {
            let next = next["id"].as_str().unwrap_or_default();
            crate::sessions::record::store::edit(dir, next, |current| {
                if !waits(current) {
                    return false;
                }
                match &after {
                    Some(a) => current.insert("after".into(), a.clone()),
                    None => current.shift_remove("after"),
                };
                true
            });
        }
        Ok(cancelled)
    });
    cancelled.unwrap_or_else(|| {
        let failure = crate::shared::state::locked_by("session dependencies", &lock, "session");
        Err(Failed::new(failure.code, failure.message))
    })
}

/// `stopSession` of a live session, past `stoppable`: the agent quit, then the record ended.
pub fn stop_live(
    call: &Call,
    dir: &Path,
    r: &Value,
    force: bool,
) -> Result<(Map<String, Value>, &'static str), Failed> {
    let outcome = quit_agent(call, r, force, false)?;
    let at = crate::shared::state::now_iso();
    let id = r["id"].as_str().unwrap_or_default();
    let written = crate::sessions::record::store::update(dir, id, |current| {
        let state = current["lastState"]["state"].as_str().unwrap_or_default();
        let ended = current.get("endedAt").cloned();
        let mut patch: crate::sessions::record::store::Patch =
            if matches!(state, "done" | "failed" | "stopped") {
                // tmux's hook may have told of the exit first; the end is Mesa's all the same.
                let mut last = current["lastState"].clone();
                last["source"] = json!("mesa");
                let at = last["at"].clone();
                vec![
                    ("endedAt", Some(ended.unwrap_or(at))),
                    ("lastState", Some(last)),
                ]
            } else {
                vec![
                    ("endedAt", Some(ended.unwrap_or_else(|| json!(at)))),
                    (
                        "lastState",
                        Some(json!({"state": "done", "confidence": 1, "at": at, "source": "mesa"})),
                    ),
                ]
            };
        if current.contains_key("sleeping") {
            patch.push(("sleeping", None));
        }
        // Its parent stopping it: its ended news then waits for the parent's next (#1445).
        if let Some(by) = crate::profile::context::window_id()
            .filter(|w| current.get("parent").is_some_and(|p| p == w.as_str()))
        {
            patch.push(("stoppedBy", Some(json!(by))));
        }
        patch
    });
    match written {
        Some(Ok(record)) => Ok((record, outcome)),
        Some(Err(message)) => Err(Failed::new("not_found", message)),
        None => Err(Failed::new(
            "locked",
            format!(
                "session {id} is locked by another mesa process ({}); retry, or delete that file if no mesa is running",
                dir.join(format!("{id}.json.lock")).display()
            ),
        )),
    }
}

/// `mesa stop` of a session: over already (nothing changes), or live, its agent asked to quit.
pub fn stop(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    // lookups::session answered for an id with no record: one got here that does not read.
    let Some(found) = crate::sessions::record::store::get(dir, id) else {
        return Some(crate::profile::fresh::unread(&dir.join(format!("{id}.json"))).answer(json));
    };
    // agentReads: a session's agent sees the record without its goal, events and capture.
    let Some((window, _)) = crate::sessions::input::send::caller(call, dir) else {
        let own = crate::profile::context::window_id().unwrap_or_default();
        return Some(crate::profile::fresh::unread(&dir.join(format!("{own}.json"))).answer(json));
    };
    let mut stop_warning = None;
    let (mut record, outcome) = if found.get("endedAt").is_some_and(truthy) {
        (found, "already-ended")
    } else {
        let found = Value::Object(found);
        if let Err(failed) = stoppable(call, &found) {
            return Some(failed.print(json));
        }
        match stop_session(call, dir, &found, call.values.given("force")) {
            Ok((record, outcome, warning)) => {
                stop_warning = warning;
                (record, outcome)
            }
            Err(failed) => return Some(failed.print(call.json)),
        }
    };
    if window.is_some() {
        for key in ["goal", "events", "capture"] {
            record.shift_remove(key);
        }
    }
    let text = match outcome {
        "exited" => format!("stopped {id}"),
        "killed" => format!("stopped {id} (window closed)"),
        "gone" => format!("stopped {id} (its window was already gone)"),
        "cancelled" => format!("cancelled {id}: it was queued, and never starts now"),
        _ => format!("session {id} had already ended"),
    };
    record.insert("outcome".into(), json!(outcome));
    record.insert("receipt".into(), Value::Null);
    let text = match stop_warning {
        Some(w) => {
            record.insert("warning".into(), json!(w));
            format!("{text}\nwarning: {w}")
        }
        None => text,
    };
    Some(say_data(call.json, &Value::Object(record), &text))
}

/// `stopDescendants`: the confirmed subtree stopped, children first, each item's outcome and
/// receipt (none: a stop keeps no receipt).
pub fn descendants(call: &Call, expected: &str) -> Option<ExitCode> {
    let id = call.arg("session");
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let Some(ordered) = crate::sessions::end::descendants::order(dir, id) else {
        // store.list threw: a record that does not read.
        let failure = crate::sessions::record::store::listed(dir).err();
        let failure = failure.unwrap_or_else(|| crate::profile::fresh::unlisted(dir));
        return Some(failure.answer(call.json));
    };
    if ordered.is_empty() {
        return Some(crate::cli::output::fail(
            call.json,
            "not_found",
            &format!("no session {id}"),
        ));
    }
    for (r, _) in &ordered {
        if !truthy(&r["endedAt"])
            && let Err(failed) = stoppable(call, r)
        {
            return Some(failed.print(call.json));
        }
    }
    let force = call.values.given("force");
    let step = |item: &Value| {
        let sid = item["id"].as_str().unwrap_or_default();
        let r = crate::sessions::record::store::get(dir, sid)
            .map(Value::Object)
            .ok_or_else(|| Failed::new("not_found", format!("no session {sid}")))?;
        let outcome = if truthy(&r["endedAt"]) {
            "already-ended"
        } else {
            stop_session(call, dir, &r, force)?.1
        };
        Ok(json!({"outcome": outcome, "receipt": null}))
    };
    let said = |result: &Value| result["outcome"].as_str().unwrap_or_default().to_owned();
    Some(crate::sessions::end::descendants::apply(
        call.json, id, &ordered, expected, step, said,
    ))
}

/// `sleepBlocker` with no blocker, for record `r` among `records` (their parents now).
fn may_sleep(
    r: &Value,
    records: &[Value],
    running: &[String],
    shown: Option<&str>,
    rule: &Rule,
) -> Option<bool> {
    let parents = crate::sessions::board::successors::parents_now(records);
    let label = format!(
        "{}:{}",
        r["tmux"]["session"].as_str()?,
        r["tmux"]["window"].as_str()?
    );
    let awake_child = records.iter().zip(&parents).any(|(c, (_, parent))| {
        parent.as_deref() == r["id"].as_str() && !truthy(&c["endedAt"]) && !truthy(&c["sleeping"])
    });
    // A hook can start a turn before the board refreshes lastState.
    let last_send = r["events"]
        .as_array()?
        .iter()
        .rev()
        .find(|e| e["type"] == "send")
        .and_then(|e| e["at"].as_str())
        .unwrap_or_default();
    let idle = crate::shared::state::now_ms()
        - crate::shared::formats::schema::iso_ms(r["lastState"]["at"].as_str()?.max(last_send))?;
    Some(
        r["kind"] == "interactive"
            && crate::agents::command::binary(r["agent"].as_str()?).is_some()
            && !truthy(&r["background"])
            && truthy(&r["agentSessionId"])
            && !truthy(&r["endedAt"])
            && !truthy(&r["sleeping"])
            && running.contains(&label)
            && (r["lastState"]["state"] == "idle" || r["lastState"]["state"] == "done")
            && shown != r["id"].as_str()
            && !awake_child
            && ((rule.minutes > 0.0
                && !truthy(&r["unread"])
                && idle as f64 >= rule.minutes * 60_000.0)
                || crate::sessions::end::worker_sleep::reported(
                    r,
                    rule.ledger,
                    rule.worker_minutes,
                    idle,
                )),
    )
}

/// The pass's minutes: `sleepAfterMinutes` for a read session, `workerSleepMinutes` for a
/// worker that reported, by the reports ledger.
struct Rule<'a> {
    minutes: f64,
    worker_minutes: f64,
    ledger: &'a Value,
}

/// `mesa sleep` (sessions/service/sleep.ts `sleepIdle`): every session idle long enough marked
/// sleeping, then its agent quit.
pub fn sleep(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // configIfAny: none is sleep off; one that does not load is its error.
    let config = match crate::profile::config::read(Path::new(&crate::profile::context::path_of(
        call, "config",
    ))) {
        Ok(config) => config,
        Err(failure) => return Some(failure.answer(json)),
    };
    let minutes = config
        .as_ref()
        .and_then(|c| c["sessions"]["sleepAfterMinutes"].as_f64())
        .unwrap_or(0.0);
    let worker_minutes = config
        .as_ref()
        .and_then(|c| c["sessions"]["workerSleepMinutes"].as_f64())
        .unwrap_or(crate::sessions::end::worker_sleep::WORKER_SLEEP_MINUTES);
    let said = |slept: Vec<String>, warning: Option<String>| {
        let mut text = if slept.is_empty() {
            "no session to put to sleep".to_owned()
        } else {
            format!("asleep: {}", slept.join(", "))
        };
        let mut data = json!({"slept": slept});
        if let Some(w) = warning {
            text.push_str(&format!("\nwarning: {w}"));
            data["warning"] = json!(w);
        }
        Some(say_data(call.json, &data, &text))
    };
    if minutes <= 0.0 && worker_minutes <= 0.0 {
        return said(Vec::new(), None);
    }
    let reports = crate::profile::context::path_of(call, "reports");
    let ledger = match crate::reports::ledger::read(Path::new(&reports)) {
        Some(Ok(state)) => state.unwrap_or_default(),
        _ => Value::Null,
    };
    let rule = Rule {
        minutes,
        worker_minutes,
        ledger: &ledger,
    };
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let readable = || -> Option<Vec<Value>> {
        Some(
            crate::sessions::record::store::readable(dir)?
                .into_iter()
                .map(Value::Object)
                .collect(),
        )
    };
    let Some(records) = readable() else {
        return Some(crate::profile::fresh::unlisted(dir).answer(json));
    };
    let socket = crate::sessions::window::tmux::socket(call).unwrap_or_default();
    let windows = match crate::sessions::window::tmux::windows(&socket, None) {
        Ok(windows) => windows,
        Err(failed) => return Some(failed.print(json)),
    };
    let running: Vec<String> = windows
        .iter()
        .filter(|w| w["dead"] != true)
        .map(|w| {
            format!(
                "{}:{}",
                w["project"].as_str().unwrap_or_default(),
                w["window"].as_str().unwrap_or_default()
            )
        })
        .collect();
    let shown = call.values.value("shown").filter(|s| !s.is_empty());
    let mut sleepers = Vec::new();
    for r in &records {
        // A record short of a window or a state's time is one sleepBlocker keeps awake.
        if may_sleep(r, &records, &running, shown, &rule) == Some(true) {
            sleepers.push(r["id"].as_str().unwrap_or_default().to_owned());
        }
    }
    let mut slept = Vec::new();
    let mut failed = Vec::new();
    for id in sleepers {
        let now = readable().unwrap_or_default();
        let may = |current: &Value| may_sleep(current, &now, &running, shown, &rule) == Some(true);
        match put_to_sleep(call, dir, &id, may) {
            Ok(true) => slept.push(id),
            Ok(false) => {}
            Err(why) => failed.push(why),
        }
    }
    let warning = (!failed.is_empty()).then(|| failed.join("; "));
    said(slept, warning)
}

/// Session `id` marked sleeping while its record `may` be, then its agent quit: whether it sleeps,
/// or why it does not.
pub(crate) fn put_to_sleep(
    call: &Call,
    dir: &Path,
    id: &str,
    may: impl Fn(&Value) -> bool,
) -> Result<bool, String> {
    let at = crate::shared::state::now_iso();
    sleep_marked(call, dir, id, json!({"at": at}), may)
}

/// `put_to_sleep` with `mark` as the record's `sleeping`, whole from the first write: the app wakes
/// a shown session it sees asleep, unless the mark says it was closed.
pub(crate) fn sleep_marked(
    call: &Call,
    dir: &Path,
    id: &str,
    mark: Value,
    may: impl Fn(&Value) -> bool,
) -> Result<bool, String> {
    let mut marked = false;
    let inbox = queue::terminal(call);
    let Some(Some(record)) = crate::shared::state::locked(&inbox, || {
        if queue::all(&inbox)
            .ok()?
            .iter()
            .any(|m| m["session"] == id && m["uncertain"] != true)
        {
            return None;
        }
        Some(crate::sessions::record::store::update(dir, id, |current| {
            if !may(&Value::Object(current.clone())) {
                return Vec::new();
            }
            marked = true;
            vec![("sleeping", Some(mark.clone()))]
        }))
    }) else {
        return Ok(false);
    };
    let record = match record {
        Some(Ok(record)) if marked => Value::Object(record),
        Some(Ok(_)) => return Ok(false),
        Some(Err(message)) => return Err(format!("session {id} did not sleep: {message}")),
        None => {
            return Err(format!(
                "session {id} did not sleep: session {id} is locked by another mesa process ({}); retry, or delete that file if no mesa is running",
                dir.join(format!("{id}.json.lock")).display()
            ));
        }
    };
    // As it was awake: its mode is read from its screen now.
    let mut awake = record;
    awake["sleeping"].take();
    if let Err(error) = quit_agent(call, &awake, false, false) {
        let _ = crate::sessions::record::store::update(dir, id, |current| {
            if current
                .get("sleeping")
                .is_some_and(|s| s["at"] == mark["at"])
            {
                vec![("sleeping", None)]
            } else {
                Vec::new()
            }
        });
        return Err(format!("session {id} did not sleep: {}", error.message));
    }
    Ok(true)
}
