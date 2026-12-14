//! The profile's `tasks.json` as core's tasks/task-file.ts reads it: the TaskFile schema, and
//! the states a reader works out (withStates, withGates).

use serde_json::{Value, json};

use crate::schema::{Enum, S, Time, def, int, list, obj, opt, parse, text};

/// `update` in tasks/tasks.ts on an id `file` lacks: core's not_found, settled under the lock as
/// its store reads; `None` (the original's) when the task is there or the file is not judged here.
pub fn unknown(
    call: &crate::dispatch::Call,
    file: &std::path::Path,
    id: &str,
) -> Option<std::process::ExitCode> {
    use crate::state::{Change, change_json};
    let unknown = change_json::<(), String>(file, |current| match valid(current) {
        Some((tasks, _)) if !tasks.iter().any(|t| t["id"] == id) => {
            Change::Fail(format!("no task {id}; see mesa tasks"))
        }
        _ => Change::Original,
    })?;
    unknown
        .err()
        .map(|message| crate::output::fail(call.json, "not_found", &message))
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
    let parsed = parse(&schema(), Some(file))??;
    let take = |key: &str| parsed[key].as_array().cloned().unwrap_or_default();
    Some((take("tasks"), take("gates")))
}

/// A task file's tasks and gates.
pub type TasksAndGates = (Vec<Value>, Vec<Value>);

/// `readJson(file, TaskFile)`: the tasks and gates, none with no file; core's invalid_config for
/// a file that is not JSON or not a task file (`None` for an issue the original words).
pub fn read(file: &std::path::Path) -> Option<Result<TasksAndGates, crate::output::Failure>> {
    if !file.exists() {
        return Some(Ok((Vec::new(), Vec::new())));
    }
    let shown = file.to_str()?;
    let bytes = std::fs::read(file).ok()?;
    let Some(raw) = crate::js_json::parse(&String::from_utf8_lossy(&bytes))? else {
        let message = format!("{shown}: task graphs is not valid JSON");
        return Some(Err(crate::output::Failure::new("invalid_config", message)));
    };
    Some(match crate::schema::check(&schema(), Some(&raw)) {
        Ok(parsed) => {
            let parsed = parsed?;
            let take = |key: &str| parsed[key].as_array().cloned().unwrap_or_default();
            Ok((take("tasks"), take("gates")))
        }
        Err(issues) => Err(crate::schema::invalid_config(shown, &issues)?),
    })
}

/// The `TaskFile` schema.
fn schema() -> S {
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
    obj(vec![
        ("tasks", def(list(task), json!([]))),
        ("gates", def(list(gate), json!([]))),
    ])
}
