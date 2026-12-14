//! `tasks.start` (tasks/tasks.ts) for `mesa worker --task <id>`: a ready task claimed `running`
//! under the lock, its worker opened with the task's spec as the goal, and each recorded on the
//! other; a start whose worker does not open puts the task back, a failed one counted
//! (`failedStart`). With another task running, whose worker's news settles it first, the original
//! decides.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::open_session::Opened;
use crate::output::{fail, say_data};
use crate::state::{Change, change_json, now_iso};
use crate::task_file::{valid, with_gates, with_states};

/// START_LIMIT: the failed starts in a row that fail a task.
const START_LIMIT: i64 = 3;

/// The claim's checks, before the worker's own: core's not_found or not-ready refusal, or the
/// task's spec; `None` for the original.
pub fn ready(call: &Call, file: &Path, id: &str) -> Option<Result<String, ExitCode>> {
    let read = change_json::<(), Result<String, (&str, String)>>(file, |current| {
        let Some((tasks, gates)) = valid(current).filter(|(t, _)| settled(t)) else {
            return Change::Original;
        };
        // Nothing written: the file stays as it is read.
        Change::Fail(
            claimable(&with_states(tasks), &gates, id)
                .map(|task| task["spec"].as_str().unwrap_or_default().to_owned()),
        )
    })?;
    Some(match read.err()? {
        Ok(spec) => Ok(spec),
        Err((code, message)) => Err(fail(call.json, code, &message)),
    })
}

/// `tasks.start` once the worker's checks passed: the claim, the worker `open` starts, and what
/// each says of the other.
pub fn start(
    call: &Call,
    file: &Path,
    sessions: &Path,
    id: &str,
    open: impl FnOnce() -> Option<Opened>,
) -> Option<ExitCode> {
    let json = call.json;
    let started_at = now_iso();
    let claimed = change_json::<Value, (&str, String)>(file, |current| {
        let Some((tasks, gates)) = valid(current).filter(|(t, _)| settled(t)) else {
            return Change::Original;
        };
        let tasks = with_states(tasks);
        let task = match claimable(&tasks, &gates, id) {
            Ok(task) => task.clone(),
            Err(refusal) => return Change::Fail(refusal),
        };
        let tasks = tasks
            .into_iter()
            .map(|mut t| {
                if t["id"] == id {
                    t["state"] = json!("running");
                    t["startedAt"] = json!(started_at);
                }
                t
            })
            .collect();
        match written(tasks, gates) {
            Some(next) => Change::Next(next, task),
            None => Change::Original,
        }
    })?;
    let before = match claimed {
        Ok(task) => task,
        Err((code, message)) => return Some(fail(json, code, &message)),
    };
    let ours = |t: &Value| t["state"] == "running" && t["startedAt"] == started_at.as_str();
    let opened = open();
    let Some(opened) = opened else {
        // The original starts it again from the start: the claim goes back as it was.
        let _ = change(
            file,
            id,
            |t| if ours(t) { before.clone() } else { t.clone() },
        );
        return None;
    };
    match opened {
        Opened::Started(worker, receipt, warning, agent_reads) => {
            let worker_id = worker["id"].as_str()?.to_owned();
            crate::records::edit(sessions, &worker_id, |r| {
                r.insert("task".into(), json!(id));
                true
            });
            let task = change(file, id, |t| {
                if !ours(t) {
                    return t.clone();
                }
                let mut next = t.as_object().cloned().unwrap_or_default();
                next.shift_remove("startFailures");
                next.insert("worker".into(), json!(worker_id));
                Value::Object(next)
            })?;
            let lost = (task["worker"] != worker_id.as_str()).then(|| {
                format!(
                    "task {id} was given back while its worker opened; {worker_id} runs without it"
                )
            });
            let warning = crate::launch::join_warnings(warning, lost);
            let worker = if agent_reads {
                crate::open_session::agent_record(worker)
            } else {
                worker
            };
            let mut data = Map::new();
            let text = format!("{} running in {worker_id}", task["id"].as_str()?);
            data.insert("task".into(), task);
            data.insert("worker".into(), Value::Object(worker));
            data.insert("receipt".into(), receipt);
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
            let _ = change(file, id, |t| match (ours(t), asked_wrong) {
                (false, _) => t.clone(),
                (true, true) => waiting(t),
                (true, false) => failed_start(t, &failure.message),
            });
            Some(failure.answer(json))
        }
        // A refusal said on the way: a usage or not_found one, so asked wrong.
        Opened::Said(code) => {
            let _ = change(file, id, |t| if ours(t) { waiting(t) } else { t.clone() });
            Some(code)
        }
    }
}

/// `update` after the claim: task `id` replaced by `next` of it, the states worked out, and
/// the task as it reads. shortcut: a task another start claimed meanwhile is not settled by its
/// worker's news here; settle it once task settling is ported.
fn change(file: &Path, id: &str, next: impl FnOnce(&Value) -> Value) -> Option<Value> {
    change_json::<Value, ()>(file, |current| {
        let Some((mut tasks, gates)) = valid(current) else {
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
        match (written(tasks, gates), shown) {
            (Some(file), Some(shown)) => Change::Next(file, shown),
            _ => Change::Fail(()),
        }
    })?
    .ok()
}

/// The file as TaskFile writes it: each task and gate in the schema's order.
fn written(tasks: Vec<Value>, gates: Vec<Value>) -> Option<Value> {
    let (tasks, gates) = valid(Some(&json!({"tasks": tasks, "gates": gates})))?;
    Some(json!({"tasks": tasks, "gates": gates}))
}

/// The claim's check: the task, `ready` as it reads (an open gate makes it `blocked`).
fn claimable<'a>(
    tasks: &'a [Value],
    gates: &[Value],
    id: &str,
) -> Result<&'a Value, (&'static str, String)> {
    let Some(found) = tasks.iter().find(|t| t["id"] == id) else {
        return Err(("not_found", format!("no task {id}; see mesa tasks")));
    };
    let reads = with_gates(std::slice::from_ref(found), gates)[0]["state"].clone();
    let reads = reads.as_str().unwrap_or_default();
    if reads != "ready" {
        let why = if reads == "blocked" {
            ": a person must resolve its gate first (mesa gates)"
        } else {
            ""
        };
        return Err(("usage", format!("task {id} is {reads}, not ready{why}")));
    }
    Ok(found)
}

/// No task running: settle() then only works out the waiting tasks' states.
fn settled(tasks: &[Value]) -> bool {
    !tasks.iter().any(|t| t["state"] == "running")
}

/// A start asked wrong: the task back to waiting, its claim's time gone.
fn waiting(t: &Value) -> Value {
    let mut next = t.as_object().cloned().unwrap_or_default();
    next.shift_remove("startedAt");
    next.insert("state".into(), json!("pending"));
    Value::Object(next)
}

/// `failedStart`: one more failed start, the task back to waiting, or failed at START_LIMIT.
fn failed_start(t: &Value, why: &str) -> Value {
    let mut next = t.as_object().cloned().unwrap_or_default();
    next.shift_remove("startedAt");
    next.shift_remove("worker");
    let count = t["startFailures"].as_i64().unwrap_or(0) + 1;
    if count >= START_LIMIT {
        next.insert("state".into(), json!("failed"));
        next.insert(
            "reason".into(),
            json!(format!("start failed {count} times: {why}")),
        );
    } else {
        next.insert("state".into(), json!("pending"));
    }
    next.insert("startFailures".into(), json!(count));
    Value::Object(next)
}
