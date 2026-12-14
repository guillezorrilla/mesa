//! The profile's `tasks.json` as core's tasks/task-file.ts reads it: the TaskFile schema, and
//! the states a reader works out (withStates, withGates).

use serde_json::{Value, json};

use crate::schema::{Enum, Time, def, int, list, obj, opt, parse, text};

/// `tasks retry` and `tasks cancel` (tasks/tasks.ts `retry`, `cancel`): task `id` changed under
/// the lock, as its store reads; not_found for an id `file` lacks. `None` (the original's) while
/// a task runs, whose worker's news settles the file first.
pub fn unknown(
    call: &crate::dispatch::Call,
    file: &std::path::Path,
    id: &str,
) -> Option<std::process::ExitCode> {
    use crate::output::Failure;
    use crate::state::{Change, change_json};
    let retry = call.name == "tasks retry";
    let changed = change_json::<Value, Failure>(file, |current| {
        let Some((tasks, gates)) = valid(current) else {
            return Change::Fail(crate::fresh::unread(file));
        };
        let Some(found) = tasks.iter().find(|t| t["id"] == id).cloned() else {
            return Change::Fail(Failure::new(
                "not_found",
                format!("no task {id}; see mesa tasks"),
            ));
        };
        if !settled(&tasks) {
            return Change::Original;
        }
        let next = if retry {
            if found["state"] != "failed" && found["state"] != "cancelled" {
                return Change::Fail(state_error(&found, "retry", "failed or cancelled"));
            }
            let mut next = found;
            if let Some(task) = next.as_object_mut() {
                for key in ["worker", "reason", "startFailures", "startedAt"] {
                    task.remove(key);
                }
            }
            next["state"] = json!("pending");
            next
        } else {
            if !is_open(&found) {
                return Change::Fail(state_error(&found, "cancel", "pending or ready"));
            }
            let mut next = found;
            next["state"] = json!("cancelled");
            next
        };
        let tasks = with_states(
            tasks
                .into_iter()
                .map(|t| if t["id"] == id { next.clone() } else { t })
                .collect(),
        );
        let shown = with_gates(&tasks, &gates)
            .into_iter()
            .find(|t| t["id"] == id)
            .unwrap_or_default();
        Change::Next(json!({"tasks": tasks, "gates": gates}), shown)
    })?;
    Some(match changed {
        Ok(task) => {
            let text = format!(
                "{} {}",
                task["id"].as_str().unwrap_or_default(),
                task["state"].as_str().unwrap_or_default()
            );
            crate::output::say_data(call.json, &task, &text)
        }
        Err(failure) => failure.answer(call.json),
    })
}

/// tasks.ts `stateError`: a running task names its worker to stop; another, the states `verb`
/// takes.
fn state_error(task: &Value, verb: &str, wanted: &str) -> crate::output::Failure {
    let s = |k: &str| task[k].as_str().unwrap_or_default().to_owned();
    let message = if task["state"] == "running" {
        let worker = task["worker"].as_str().unwrap_or("<worker>");
        format!(
            "task {} is running; stop its worker first: mesa stop {worker}",
            s("id")
        )
    } else {
        format!(
            "{verb} takes a {wanted} task; {} is {}",
            s("id"),
            s("state")
        )
    };
    crate::output::Failure::new("usage", message)
}

/// No task running: the store's settle() then only works out the waiting tasks' states.
pub fn settled(tasks: &[Value]) -> bool {
    !tasks.iter().any(|t| t["state"] == "running")
}

pub fn is_open(t: &Value) -> bool {
    t["state"] == "pending" || t["state"] == "ready"
}

pub fn is_live(t: &Value) -> bool {
    is_open(t) || t["state"] == "running"
}

/// `withStates`: a waiting task is ready when every dep before it succeeded, else pending.
pub fn with_states(tasks: Vec<Value>) -> Vec<Value> {
    let mut states: Vec<(Value, Value)> = Vec::new();
    tasks
        .into_iter()
        .map(|mut task| {
            if is_open(&task) {
                let deps = task["deps"].as_array().cloned().unwrap_or_default();
                let ready = deps.iter().all(|dep| {
                    states
                        .iter()
                        .rev()
                        .find(|(id, _)| id == dep)
                        .is_some_and(|(_, s)| s == "succeeded")
                });
                task["state"] = json!(if ready { "ready" } else { "pending" });
            }
            states.push((task["id"].clone(), task["state"].clone()));
            task
        })
        .collect()
}

/// `withGates`: a live task with an open gate reads `blocked`.
pub fn with_gates(tasks: &[Value], gates: &[Value]) -> Vec<Value> {
    let gated: Vec<&Value> = gates
        .iter()
        .filter(|g| g.get("resolvedAt").is_none())
        .map(|g| &g["task"])
        .collect();
    tasks
        .iter()
        .map(|t| {
            let mut t = t.clone();
            if gated.contains(&&t["id"]) && is_live(&t) {
                t["state"] = json!("blocked");
            }
            t
        })
        .collect()
}

/// The `TaskFile` schema in tasks/task-file.ts: the tasks and gates with their keys in the
/// schema's order, `[]` for a missing list; `None` for anything it would refuse.
pub fn valid(file: Option<&Value>) -> Option<(Vec<Value>, Vec<Value>)> {
    let Some(file) = file else {
        return Some((Vec::new(), Vec::new()));
    };
    let states = &[
        "pending",
        "ready",
        "running",
        "blocked",
        "succeeded",
        "failed",
        "cancelled",
    ];
    let task = obj(vec![
        ("id", text()),
        ("spec", text()),
        ("graph", text()),
        ("deps", list(text())),
        ("state", Enum(states)),
        ("coordinator", opt(text())),
        ("createdAt", Time),
        ("startedAt", opt(Time)),
        ("worker", opt(text())),
        ("reason", opt(text())),
        ("startFailures", opt(int(1.0, 9_007_199_254_740_991.0))),
    ]);
    let gate = obj(vec![
        ("id", text()),
        ("task", text()),
        ("question", text()),
        ("options", list(text())),
        ("by", opt(text())),
        ("at", Time),
        ("option", opt(text())),
        ("resolvedAt", opt(Time)),
    ]);
    let shape = obj(vec![
        ("tasks", def(list(task), json!([]))),
        ("gates", def(list(gate), json!([]))),
    ]);
    let parsed = parse(&shape, Some(file))??;
    let take = |key: &str| parsed[key].as_array().cloned().unwrap_or_default();
    Some((take("tasks"), take("gates")))
}
