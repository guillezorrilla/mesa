//! `mesa automations tick` with the scheduler installed and a rule enabled
//! (automations/service.ts `tick`, triggers.ts `observeRules`): the cron, file and state rules
//! observed into the run ledger, runs queued (pending when their guardrail asks), the worker
//! claimed, the runs it interrupts failed and their sessions stopped, waiting runs whose rule is
//! gone cancelled, the worker let go, and the notices delivered. A tick that would run an action is
//! the original's.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::dispatch::Call;

/// triggers.ts `due`: the latest minute in (after, until] that matches `expression`, in local
/// time; `None` when unsure. It walks back from `until` and skips a day that cannot match whole,
/// where the original walks every minute forward: the same minute, without a minute-by-minute
/// walk over a long gap.
fn due(expression: &str, after: i64, until: i64) -> Option<Option<i64>> {
    let fields = crate::automation_rules::cron_fields(expression)?;
    let words: Vec<&str> = crate::schema::js_trim(expression)
        .split(crate::schema::is_js_space)
        .filter(|w| !w.is_empty())
        .collect();
    let any_day = words[2] == "*" || words[4] == "*";
    let first = after.div_euclid(60_000) * 60_000 + 60_000;
    let mut at = until.div_euclid(60_000) * 60_000;
    while at >= first {
        let local = crate::local_time::at(at)?;
        let weekday = (at + crate::local_time::offset_ms(at)?)
            .div_euclid(86_400_000)
            .wrapping_add(4)
            .rem_euclid(7);
        let has = |n: usize, v: i64| fields[n][v as usize];
        let (day, wday) = (has(2, local.day), has(4, weekday));
        let days = if any_day { day && wday } else { day || wday };
        if !(has(3, local.month) && days) {
            // Back to the day before: the wall clock's minutes since midnight, less an hour, so a
            // change of offset today never skips a minute of the day before.
            let since_midnight = local.hour * 60 + local.minute;
            at -= (since_midnight + 1 - 60).max(1) * 60_000;
            continue;
        }
        if has(0, local.minute) && has(1, local.hour) {
            return Some(Some(at));
        }
        at -= 60_000;
    }
    Some(None)
}

/// `observeRules` over `ledger`, with the board's `rows` for state rules: each rule that
/// triggers, with its trigger; `None` when unsure.
fn observe(
    call: &Call,
    ledger: &mut Map<String, Value>,
    rules: &[&Value],
    rows: &[Value],
    now: i64,
) -> Option<Vec<(Value, Value)>> {
    let at = crate::state::iso(now);
    let observed_at = ledger
        .get("observedAt")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let registry =
        crate::projects::registry(Path::new(&crate::profile::path_of(call, "registry")))?;
    let mut observed = Vec::new();
    for rule in rules {
        let key = hex(Sha256::digest(crate::js_json::compact(rule).as_bytes()).as_slice());
        match rule["when"].as_str()? {
            "cron" => {
                let after = match &observed_at {
                    Some(at) => crate::schema::iso_ms(at)?,
                    None => now - 60_000,
                };
                if let Some(occurrence) = due(rule["cron"].as_str()?, after, now)? {
                    let value = crate::state::iso(occurrence);
                    observed.push((
                        (*rule).clone(),
                        json!({"kind": "cron", "at": at, "value": value}),
                    ));
                }
            }
            "file" => {
                // findProject: an unregistered project throws, which the original words.
                let project = registry.iter().find(|e| e["name"] == rule["project"])?;
                let value = match crate::files::checked_file(
                    project["path"].as_str()?,
                    rule["file"].as_str()?,
                )? {
                    Ok(path) => hex(Sha256::digest(std::fs::read(path).ok()?).as_slice()),
                    Err(("not_found", _)) => "missing".to_owned(),
                    Err(_) => return None,
                };
                let observations = ledger.get_mut("observations")?.as_object_mut()?;
                if let Some(previous) = observations.insert(key, json!(value))
                    && previous != json!(value)
                {
                    let trigger =
                        json!({"kind": "file", "at": at, "previous": previous, "value": value});
                    observed.push(((*rule).clone(), trigger));
                }
            }
            "state" => {
                let observations = ledger.get_mut("observations")?.as_object_mut()?;
                for trigger in state_triggers(observations, rule, &key, rows, &at)? {
                    observed.push(((*rule).clone(), trigger));
                }
            }
            _ => return None,
        }
    }
    if observed_at.is_none_or(|o| at > o) {
        ledger.insert("observedAt".into(), json!(at));
    }
    Some(observed)
}

/// The state branch of `observeRules`: each managed, non-terminal session of the rule's project
/// observed under `<key>:<id>`, and a trigger for each that changed into the rule's state.
fn state_triggers(
    observations: &mut Map<String, Value>,
    rule: &Value,
    key: &str,
    rows: &[Value],
    at: &str,
) -> Option<Vec<Value>> {
    let mut triggers = Vec::new();
    for row in rows.iter().filter(|r| {
        r["managed"] == true && r["project"] == rule["project"] && r["agent"] != "terminal"
    }) {
        let value = row["lastState"]["state"].clone();
        let previous = observations.insert(format!("{key}:{}", row["id"].as_str()?), value.clone());
        if let Some(previous) = previous
            && previous != value
            && value == rule["state"]
        {
            let mut trigger = json!({"kind": "state", "at": at, "session": row["id"], "previous": previous, "value": value});
            for k in ["confidence", "source"] {
                if let Some(v) = row["lastState"].get(k) {
                    trigger[k] = v.clone();
                }
            }
            if let Some(decision) = row.get("decision").filter(|d| crate::js_json::truthy(d)) {
                trigger["decision"] = decision.clone();
            }
            triggers.push(trigger);
        }
    }
    Some(triggers)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn busy(ledger: &Map<String, Value>) -> bool {
    ledger
        .get("worker")
        .and_then(|w| w["pid"].as_f64())
        .is_some_and(crate::process::alive)
}

/// The tick's claim: the observed runs queued, then the worker claimed unless a live one holds it.
/// The runs the claim interrupts (those running), or `Some(None)` when busy; `None` when unsure.
fn claim(
    call: &Call,
    ledger: &mut Map<String, Value>,
    enabled: &[&Value],
    rows: &[Value],
    now: i64,
    token: &str,
) -> Option<Option<Vec<Value>>> {
    for (rule, trigger) in observe(call, ledger, enabled, rows, now)? {
        let status = if rule["guardrail"] == "ask" {
            "pending"
        } else {
            "queued"
        };
        let id = crate::receipt_write::ulid(crate::state::now_ms())?;
        let run = json!({"id": id, "rule": rule, "trigger": trigger, "status": status, "approved": false});
        ledger.get_mut("runs")?.as_array_mut()?.push(run);
    }
    if busy(ledger) {
        return Some(None);
    }
    let interrupted = ledger["runs"]
        .as_array()?
        .iter()
        .filter(|r| r["status"] == "running")
        .map(|r| r["id"].clone())
        .collect();
    ledger.insert(
        "worker".into(),
        json!({"token": token, "pid": std::process::id()}),
    );
    Some(Some(interrupted))
}

/// The loop's first pass: waiting runs whose rule is no longer enabled as written, cancelled;
/// whether a queued run is left.
fn settle(ledger: &mut Map<String, Value>, rules: &[Value]) -> Option<bool> {
    let at = crate::state::iso(crate::state::now_ms());
    let current: Vec<String> = rules
        .iter()
        .filter(|r| r["enabled"] == true)
        .map(crate::js_json::compact)
        .collect();
    let mut queued = false;
    for run in ledger.get_mut("runs")?.as_array_mut()?.iter_mut() {
        if run["status"] != "queued" && run["status"] != "pending" {
            continue;
        }
        if current.contains(&crate::js_json::compact(&run["rule"])) {
            queued |= run["status"] == "queued";
            continue;
        }
        let run = run.as_object_mut()?;
        run.insert("status".into(), json!("cancelled"));
        run.insert("endedAt".into(), json!(at));
        run.insert("reason".into(), json!("rule removed, disabled or changed"));
    }
    Some(queued)
}

/// The sessions of the `interrupted` runs that are not over, which the tick stops (with force)
/// before it fails their runs; `None` when a stop is the original's, before anything is written.
fn to_stop(call: &Call, interrupted: &[Value]) -> Option<Vec<Value>> {
    if interrupted.is_empty() {
        return Some(Vec::new());
    }
    let dir = crate::profile::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let mut stops = Vec::new();
    for r in crate::records::readable(dir)? {
        let run = r.get("automation").map(|a| &a["run"]);
        if run.is_some_and(|run| interrupted.contains(run)) && !crate::open_session::is_over(&r) {
            let r = Value::Object(r);
            crate::stop::stoppable(call, dir, &r)?;
            stops.push(r);
        }
    }
    Some(stops)
}

/// The tick for the profile's `rules` with its scheduler installed; `None` when the original
/// would act (an action, a stop or a notice this port does not take), before anything is written.
pub fn answer(call: &Call, rules: &[Value]) -> Option<ExitCode> {
    match tick(call, rules) {
        Ok(Some(code)) | Err(code) => Some(code),
        Ok(None) => None,
    }
}

/// The run ledger at `file` does not read or write: core's error for it.
fn ledger_lost(json: bool, file: &Path) -> ExitCode {
    let message = format!(
        "{} does not read as the automation run ledger",
        file.display()
    );
    crate::output::fail(json, "invalid_config", &message)
}

/// `tick` (automations/service.ts): the answer, `Ok(None)` for the original's, or the error.
fn tick(call: &Call, rules: &[Value]) -> Result<Option<ExitCode>, ExitCode> {
    let json = call.json;
    let enabled: Vec<&Value> = rules.iter().filter(|r| r["enabled"] == true).collect();
    let file = crate::profile::path_of(call, "automationState");
    let file = Path::new(&file);
    let lost = || ledger_lost(json, file);
    let internal = |what: &str| crate::output::fail(json, "internal", what);
    let now = crate::state::now_ms();
    let token = crate::receipt_write::ulid(now).ok_or_else(|| internal("Invalid time value"))?;
    let mut before = crate::scheduler::run_ledger(file).ok_or_else(lost)?;
    let inert = || {
        let data = json!({"inert": true, "runs": []});
        crate::output::say_data(json, &data, "inert: true\nruns: []")
    };
    if before["installed"] != true {
        return Ok(Some(inert()));
    }
    // The board's rows, looked at before the claim as the original does.
    let rows = if enabled.iter().any(|r| r["when"] == "state") {
        match crate::board::empty(call) {
            Some(()) => Vec::new(),
            None => crate::board_look::rows(call, "board")
                .ok_or_else(|| internal("the board does not read"))?,
        }
    } else {
        Vec::new()
    };
    let unobserved = || internal("the automation rules could not be observed");
    // Settled on the ledger as read before anything is written: the claim and what follows it.
    let trial = claim(call, &mut before, &enabled, &rows, now, &token).ok_or_else(unobserved)?;
    let interrupted = trial.clone().unwrap_or_default();
    // The runs the loop would run, each one this port runs.
    let queued = if trial.is_some() {
        let mut after = before.clone();
        settle(&mut after, rules).ok_or_else(lost)?;
        let queued: Vec<&Value> = after["runs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["status"] == "queued")
            .collect();
        if !queued
            .iter()
            .all(|r| crate::automation_action::ready(call, r))
        {
            return Ok(None);
        }
        !queued.is_empty()
    } else {
        false
    };
    let Some(stops) = to_stop(call, &interrupted) else {
        return Ok(None);
    };
    // A ledger yaml.rs cannot write (a character past U+FFFF) is the original's, found before the
    // notices are sent; a failed run's notice says no more than the ledger does.
    crate::yaml::write(&Value::Object(before.clone()), None);
    // The notices as `notifications deliver` sends them (a busy tick sends none): before the
    // claim when it fails no run, after the failures otherwise, when a helper to run is the
    // original's.
    let notification = match &trial {
        None => Value::Null,
        Some(i) if i.is_empty() && !queued => match crate::inbox::deliver(call) {
            Some(sent) => sent,
            None => return Ok(None),
        },
        Some(_) => {
            if std::env::var_os("MESA_NOTIFICATION_HELPER").is_some() {
                return Ok(None);
            }
            Value::Null
        }
    };
    // Under the ledger's lock: None for another tick's claim between the trial and here (the
    // original's), else the claim or the error.
    let taken = crate::state::locked(file, || -> Option<Result<Option<Vec<Value>>, ExitCode>> {
        let Some(mut ledger) = crate::scheduler::run_ledger(file) else {
            return Some(Err(lost()));
        };
        if ledger["installed"] != true {
            // Uninstalled meanwhile: core's claim says busy.
            return Some(Ok(None));
        }
        let Some(claimed) = claim(call, &mut ledger, &enabled, &rows, now, &token) else {
            return Some(Err(unobserved()));
        };
        if claimed.as_ref().is_some_and(|c| *c != interrupted)
            || claimed.is_some() && settle(&mut ledger.clone(), rules) != Some(queued)
        {
            return None;
        }
        if crate::scheduler::save(file, &ledger).is_none() {
            return Some(Err(lost()));
        }
        Some(Ok(claimed))
    });
    let claimed = match taken {
        None => {
            let lock = std::path::PathBuf::from(format!("{}.lock", file.display()));
            let failure =
                crate::state::locked_by("the automation run ledger", &lock, "automations");
            return Err(failure.answer(json));
        }
        Some(None) => return Ok(None),
        Some(Some(claimed)) => claimed?,
    };
    let release = || {
        crate::scheduler::update_runs(file, |ledger| {
            if ledger.get("worker").is_some_and(|w| w["token"] == token) {
                ledger.shift_remove("worker");
            }
        })
        .ok_or_else(lost)
    };
    // A worker that came up meanwhile: busy, with the notices already sent.
    let data = if claimed.is_some() {
        let dir = crate::profile::path_of(call, "sessions");
        for r in &stops {
            if let Err(failed) = crate::stop::stop_live(call, Path::new(&dir), r, true) {
                release()?;
                return Ok(Some(failed.print(json)));
            }
        }
        if !interrupted.is_empty() {
            crate::scheduler::update_runs(file, |ledger| {
                let at = crate::state::now_iso();
                let runs = ledger.get_mut("runs").and_then(Value::as_array_mut);
                for run in runs.into_iter().flatten() {
                    if interrupted.contains(&run["id"])
                        && run["status"] == "running"
                        && let Some(run) = run.as_object_mut()
                    {
                        run.insert("status".into(), json!("failed"));
                        let reason = "scheduler interrupted; action was not replayed";
                        run.insert("reason".into(), json!(reason));
                        run.insert("endedAt".into(), json!(at));
                    }
                }
            })
            .ok_or_else(lost)?;
        }
        let mut completed = Vec::new();
        loop {
            let at = crate::state::now_iso();
            let next = crate::scheduler::update_runs(file, |l| -> Option<Value> {
                if l["installed"] != true || !l.get("worker").is_some_and(|w| w["token"] == token) {
                    return None;
                }
                settle(l, rules)?;
                let next = l["runs"]
                    .as_array_mut()?
                    .iter_mut()
                    .find(|r| r["status"] == "queued")?;
                // shortcut: a run another tick queued since the trial, of an action this port
                // does not run, stays queued for the next tick; rare, as both ticks race the minute.
                if !crate::automation_action::ready(call, next) {
                    return None;
                }
                next["status"] = json!("running");
                next["startedAt"] = json!(at);
                Some(next.clone())
            })
            .ok_or_else(lost)?;
            let Some(run) = next else { break };
            let Some(outcome) = crate::automation_action::automation(call, &run) else {
                // Nothing was done: the run goes back to the queue for the original, which this
                // tick then is. shortcut: runs this tick finished before are not in its answer.
                crate::scheduler::update_runs(file, |l| {
                    let found = l["runs"]
                        .as_array_mut()
                        .and_then(|runs| runs.iter_mut().find(|r| r["id"] == run["id"]))
                        .and_then(Value::as_object_mut);
                    if let Some(r) = found {
                        r.insert("status".into(), json!("queued"));
                        r.shift_remove("startedAt");
                    }
                })
                .ok_or_else(lost)?;
                release()?;
                return Ok(None);
            };
            let ended = crate::state::now_iso();
            let changed = crate::scheduler::update_runs(file, |l| {
                // updateRun: a run gone from the ledger is not found.
                let r = l["runs"]
                    .as_array_mut()?
                    .iter_mut()
                    .find(|r| r["id"] == run["id"])?;
                match &outcome {
                    Ok(result) => {
                        r["status"] = json!("done");
                        r["endedAt"] = json!(ended);
                        r["result"] = result.clone();
                    }
                    Err((ask, reason)) => {
                        r["status"] = json!(if *ask { "pending" } else { "failed" });
                        r["reason"] = json!(reason);
                        if !ask {
                            r["endedAt"] = json!(ended);
                        }
                    }
                }
                Some(r.clone())
            })
            .ok_or_else(lost)?;
            let Some(changed) = changed else {
                release()?;
                let message = format!(
                    "no automation run {}",
                    run["id"].as_str().unwrap_or_default()
                );
                return Err(crate::output::fail(json, "not_found", &message));
            };
            completed.push(changed);
        }
        release()?;
        let notification = if interrupted.is_empty() && !queued {
            notification
        } else {
            // shortcut: an Inbox the port does not read here is found only after the stops and
            // the failures are written; the original, run then, claims again and finds nothing
            // left to do, so it answers as this tick would.
            match crate::inbox::deliver(call) {
                Some(sent) => sent,
                None => return Ok(None),
            }
        };
        json!({"inert": false, "runs": completed, "notification": notification})
    } else {
        json!({"busy": true, "runs": []})
    };
    let text = match json {
        true => String::new(),
        false => crate::yaml::write(&data, None),
    };
    Ok(Some(crate::output::say_data(json, &data, text.trim_end())))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's walk, every minute forward.
    fn walked(expression: &str, after: i64, until: i64) -> Option<Option<i64>> {
        let mut latest = None;
        let mut at = after.div_euclid(60_000) * 60_000 + 60_000;
        while at <= until {
            if due(expression, at - 60_000, at)?.is_some() {
                latest = Some(at);
            }
            at += 60_000;
        }
        Some(latest)
    }

    #[test]
    fn the_walk_back_finds_the_minute_the_walk_forward_does() {
        let start = 1_772_000_000_000; // 2026-02-25
        for expression in [
            "0 9 * * 1",
            "30 2 * 3 *",
            "*/7 * 1-3 * 0",
            "0 0 29 2 *",
            "5 23 * * *",
        ] {
            for (after, days) in [(0, 2), (17, 9), (33, 14)] {
                let after = start + after * 3_600_000;
                let until = after + days * 86_400_000;
                assert_eq!(
                    due(expression, after, until),
                    walked(expression, after, until),
                    "{expression}"
                );
            }
        }
    }

    #[test]
    fn a_session_turning_to_the_rules_state_triggers_once() {
        let rule = json!({"project": "p", "state": "idle"});
        let row = |id: &str, state: &str, agent: &str| json!({"id": id, "managed": true, "project": "p", "agent": agent, "lastState": {"state": state, "confidence": 0.7, "source": "hook"}});
        let mut seen = Map::new();
        let first = [
            row("a", "working", "claude"),
            row("t", "working", "terminal"),
        ];
        assert_eq!(
            state_triggers(&mut seen, &rule, "k", &first, "T"),
            Some(vec![])
        );
        assert_eq!(
            seen,
            json!({"k:a": "working"})
                .as_object()
                .cloned()
                .unwrap_or_default()
        );
        let then = [row("a", "idle", "claude")];
        let fired = state_triggers(&mut seen, &rule, "k", &then, "T").unwrap_or_default();
        assert_eq!(
            fired,
            vec![
                json!({"kind": "state", "at": "T", "session": "a", "previous": "working", "value": "idle", "confidence": 0.7, "source": "hook"})
            ]
        );
        assert_eq!(
            state_triggers(&mut seen, &rule, "k", &then, "T"),
            Some(vec![])
        );
    }

    #[test]
    fn a_minute_past_is_due_for_every_minute() {
        assert_eq!(due("* * * * *", 0, 120_000), Some(Some(120_000)));
        assert_eq!(due("* * * * *", 0, 59_999), Some(None));
    }
}
