//! `tasks.start` (tasks/tasks.ts) for `mesa worker --task <id>`: a ready task claimed `running`
//! under the lock, its worker opened with the task's spec as the goal, and each recorded on the
//! other; a start whose worker does not open puts the task back, a failed one counted
//! (`failedStart`). The file is settled by the running tasks' workers' news first, as the store reads.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::start::open::Opened;
use crate::shared::state::{Change, change_json, now_iso};
use crate::tasks::file::{failed_start, next_file, settled_file, valid, with_gates, with_states};

/// The claim's checks, before the worker's own: core's not_found or not-ready refusal, or the
/// task's spec.
pub fn ready(call: &Call, file: &Path, id: &str) -> Option<Result<String, ExitCode>> {
    let (_, checked) = super::verification::before_change(call, file);
    let read =
        change_json::<(), Result<String, Failure>>(file, |current| {
            // Nothing written: the file stays as it is read.
            Change::Fail(checked(current).and_then(|(tasks, gates)| {
                claimable(&tasks, &gates, id).map(super::criteria::goal)
            }))
        });
    let spec = match read {
        Some(Err(read)) => read,
        _ => Err(crate::profile::fresh::unchanged(file)),
    };
    Some(spec.map_err(|failure| failure.answer(call.json)))
}

/// `tasks.start` once the worker's checks passed: the claim, the worker `open` starts, and what
/// each says of the other.
pub fn start(
    call: &Call,
    file: &Path,
    id: &str,
    reused: Option<&str>,
    open: impl FnOnce() -> Option<Opened>,
) -> Option<ExitCode> {
    let json = call.json;
    let started_at = now_iso();
    let mut contention = std::time::Duration::ZERO;
    let claimed = loop {
        let (verified, checked) = super::verification::before_change(call, file);
        let take = |current: Option<&Value>| {
            let (tasks, gates) = match checked(current) {
                Ok(read) => read,
                Err(failure) => return Change::Fail(failure),
            };
            let task = match claimable(&tasks, &gates, id) {
                Ok(task) => task.clone(),
                Err(refusal) => return Change::Fail(refusal),
            };
            let tasks: Vec<Value> = tasks
                .into_iter()
                .map(|mut t| {
                    if t["id"] == id {
                        t["state"] = json!("running");
                        t["startedAt"] = json!(started_at);
                    }
                    t
                })
                .collect();
            Change::Next(written(next_file(tasks, gates)), task)
        };
        if !verified {
            break change_json(file, take);
        }
        let since = std::time::Instant::now();
        match crate::shared::state::change_json_now(file, take) {
            Some(Err(failure)) if failure.code == "locked" => {}
            Some(result) => break Some(result),
            None if crate::shared::state::Lock::take_file(file).is_none() => break None,
            None => {}
        }
        // Refresh after a collision. Git and file reads do not spend the lock wait budget.
        contention += since.elapsed();
        if contention >= std::time::Duration::from_secs(2) {
            break None;
        }
    }
    .unwrap_or_else(|| Err(crate::profile::fresh::unchanged(file)));
    let before = match claimed {
        Ok(task) => task,
        Err(failure) => return Some(failure.answer(json)),
    };
    let ours = |t: &Value| t["state"] == "running" && t["startedAt"] == started_at.as_str();
    let opened = open();
    let Some(opened) = opened else {
        // The original starts it again from the start: the claim goes back as it was.
        let _ = change(call, file, id, |t| {
            if ours(t) { before.clone() } else { t.clone() }
        });
        return None;
    };
    match opened {
        Opened::Started(worker, receipt, warning, agent_reads) => {
            let worker_id = worker["id"].as_str().unwrap_or_default().to_owned();
            let task = change(call, file, id, |t| {
                if !ours(t) {
                    return t.clone();
                }
                let mut next = t.as_object().cloned().unwrap_or_default();
                next.shift_remove("startFailures");
                next.insert("worker".into(), json!(worker_id));
                Value::Object(next)
            });
            // The task cannot be gone (tasks are never removed): a change that does not write
            // leaves the task as claimed.
            let task = task.unwrap_or_else(|| with_gates(&[before], &[]).remove(0));
            let lost = (task["worker"] != worker_id.as_str()).then(|| {
                format!(
                    "task {id} was given back while its worker opened; {worker_id} runs without it"
                )
            });
            let warning = crate::sessions::start::launch::join_warnings(warning, lost);
            if !call.values.given("full") {
                let reused = reused.map(str::to_owned);
                let extra = [("reused", reused), ("warning", warning)];
                let (data, text) =
                    crate::sessions::start::open::worker_receipt(&worker, Some(id), &extra);
                return Some(say_data(json, &data, &text));
            }
            let worker = if agent_reads {
                crate::sessions::start::open::agent_record(worker)
            } else {
                worker
            };
            let mut data = Map::new();
            let text = format!("{id} running in {worker_id}");
            data.insert("task".into(), task);
            data.insert("worker".into(), Value::Object(worker));
            data.insert("receipt".into(), receipt);
            let text = match reused {
                Some(path) => {
                    data.insert("reused".into(), json!(path));
                    format!("{text}\nreused: {path}")
                }
                None => text,
            };
            let text = match &warning {
                Some(w) => {
                    data.insert("warning".into(), json!(w));
                    format!("{text}\nwarning: {w}")
                }
                None => text,
            };
            Some(say_data(json, &Value::Object(data), &text))
        }
        Opened::Refused(failure) => {
            let asked_wrong = failure.code == "usage" || failure.code == "not_found";
            let _ = change(call, file, id, |t| match (ours(t), asked_wrong) {
                (false, _) => t.clone(),
                (true, true) => waiting(t),
                (true, false) => failed_start(t, &failure.message),
            });
            Some(failure.answer(json))
        }
        // A refusal said on the way: a usage or not_found one, so asked wrong.
        Opened::Said(code) => {
            let _ = change(
                call,
                file,
                id,
                |t| if ours(t) { waiting(t) } else { t.clone() },
            );
            Some(code)
        }
    }
}

/// `update` after the claim: task `id` replaced by `next` of it, the states worked out, and
/// the task as it reads, the file settled first.
fn change(call: &Call, file: &Path, id: &str, next: impl FnOnce(&Value) -> Value) -> Option<Value> {
    change_json::<Value, ()>(file, |current| {
        let Ok((mut tasks, gates)) = settled_file(call, file, current) else {
            return Change::Fail(());
        };
        let Some(at) = tasks.iter().position(|t| t["id"] == id) else {
            return Change::Fail(());
        };
        tasks[at] = next(&tasks[at]);
        let tasks = with_states(tasks);
        let shown = with_gates(&tasks, &gates)
            .into_iter()
            .find(|t| t["id"] == id);
        match shown {
            Some(shown) => Change::Next(written(next_file(tasks, gates)), shown),
            None => Change::Fail(()),
        }
    })?
    .ok()
}

/// The file as TaskFile writes it: each task and gate in the schema's order (as read, for one
/// the schema would refuse, which no change here makes).
fn written(file: Value) -> Value {
    match valid(Some(&file)) {
        Some((tasks, gates)) => json!({"tasks": tasks, "gates": gates}),
        None => file,
    }
}

/// Read the current attempt, including reports not yet applied to the tasks file.
pub(crate) fn active(call: &Call, id: &str) -> Result<Option<Value>, Failure> {
    let file = crate::profile::context::path_of(call, "tasks");
    let (tasks, _) = super::commands::peek(Path::new(&file))?;
    let task = tasks.into_iter().filter(|t| t["id"] == id).collect();
    Ok(super::file::settle(call, task)?
        .pop()
        .filter(|t| t["state"] == "running" || t["state"] == "queued"))
}

/// Transfer a running attempt before its old worker stops and settlement marks it failed.
pub(crate) fn handoff(call: &Call, task: &str, from: &str, to: &str) -> Result<(), Failure> {
    let file = crate::profile::context::path_of(call, "tasks");
    super::commands::change(call, Path::new(&file), |mut tasks, gates| {
        let Some(active) = tasks.iter_mut().find(|t| {
            t["id"] == task
                && t["worker"] == from
                && (t["state"] == "running" || t["state"] == "queued")
        }) else {
            return Err(Failure::usage(format!("{from} no longer owns task {task}")));
        };
        if active["state"] == "queued" {
            // Handoff supplies the assigned spec as the successor's launch goal.
            active["state"] = json!("running");
            active["startedAt"] = json!(crate::shared::state::now_iso());
        }
        active["worker"] = json!(to);
        Ok((tasks, gates, ()))
    })
}

/// The claim's check: the task, `ready` as it reads (an open gate makes it `blocked`).
pub(crate) fn claimable<'a>(
    tasks: &'a [Value],
    gates: &[Value],
    id: &str,
) -> Result<&'a Value, Failure> {
    let Some(found) = tasks.iter().find(|t| t["id"] == id) else {
        return Err(Failure::new(
            "not_found",
            format!("no task {id}; see mesa tasks"),
        ));
    };
    if crate::bots::items::hand::is_persons(found)
        && crate::tasks::activity::actor() != crate::tasks::activity::PERSON
    {
        return Err(Failure::usage(format!(
            "item #{} is the person's now: only they start work on it",
            found["number"]
        )));
    }
    let reads = with_gates(std::slice::from_ref(found), gates)[0]["state"].clone();
    let reads = reads.as_str().unwrap_or_default();
    if reads != "ready" {
        let why = if reads == "blocked" {
            ": a person must resolve its gate first (mesa gates)"
        } else {
            ""
        };
        return Err(Failure::new(
            "usage",
            format!("task {id} is {reads}, not ready{why}"),
        ));
    }
    Ok(found)
}

/// A start asked wrong: the task back to waiting, its claim's time gone.
fn waiting(t: &Value) -> Value {
    let mut next = t.as_object().cloned().unwrap_or_default();
    next.shift_remove("startedAt");
    next.insert("state".into(), json!("pending"));
    Value::Object(next)
}
