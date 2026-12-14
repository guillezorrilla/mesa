//! The profile's `tasks.json` as core's tasks/task-file.ts reads it: the TaskFile schema, and
//! the states a reader works out (withStates, withGates).

use serde_json::{Value, json};

use crate::dispatch::Call;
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

/// START_LIMIT: the failed starts in a row that fail a task.
const START_LIMIT: i64 = 3;
/// START_GRACE_MS: how long a claimed start may go without its worker.
const START_GRACE_MS: i64 = 30 * 60_000;

/// `failedStart`: one more failed start, the task back to waiting, or failed at START_LIMIT.
pub fn failed_start(t: &Value, why: &str) -> Value {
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

/// A worker's news (task-file.ts `WorkerNews`): its newest explicit report, and whether it ended.
pub type News = (Option<Value>, bool);

/// `settle`: each running task settled by its worker's news from `news_of` (a `done` report
/// succeeds it, `failed` fails it with the report's text, an ended worker with neither fails it),
/// a claim whose worker never opened within the grace counted as a failed start; then withStates.
/// `None` where a worker's news does not read.
pub fn settle(
    tasks: Vec<Value>,
    now: i64,
    news_of: impl Fn(&str) -> Option<News>,
) -> Option<Vec<Value>> {
    let mut out = Vec::with_capacity(tasks.len());
    for mut task in tasks {
        if task["state"] == "running" {
            match task["worker"].as_str() {
                None => {
                    let since = task["startedAt"].as_str().or(task["createdAt"].as_str());
                    let since = since.and_then(crate::schema::iso_offset_ms)?;
                    if now - since > START_GRACE_MS {
                        task = failed_start(&task, "its worker never opened");
                    }
                }
                Some(worker) => {
                    let (report, ended) = news_of(worker)?;
                    let kind = report.as_ref().map(|r| r["kind"].clone());
                    if kind.as_ref().is_some_and(|k| k == "done") {
                        task["state"] = json!("succeeded");
                    } else if kind.as_ref().is_some_and(|k| k == "failed") {
                        task["state"] = json!("failed");
                        task["reason"] = report.map(|r| r["message"].clone()).unwrap_or_default();
                    } else if ended {
                        task["state"] = json!("failed");
                        task["reason"] = json!("ended without a report");
                    }
                }
            }
        }
        out.push(task);
    }
    Some(with_states(out))
}

/// task-store.ts `change`'s read: the file `valid`, its running tasks settled by each worker's
/// explicit report in the ledger (`keptReport`) and its record (`ended`: gone or ended), in the
/// schema's key order. `None` for a file that does not validate, or news that does not read.
pub fn settled_file(call: &Call, current: Option<&Value>) -> Option<(Vec<Value>, Vec<Value>)> {
    let (tasks, gates) = valid(current)?;
    let tasks = if tasks.iter().any(|t| t["state"] == "running") {
        let ledger = crate::profile::path(call, "reports")?;
        let state = crate::report_ledger::read(std::path::Path::new(&ledger))?.ok()?;
        let explicit = state.map(|s| s["explicit"].clone()).unwrap_or_default();
        let dir = crate::profile::path(call, "sessions")?;
        let news = |worker: &str| -> Option<News> {
            let record = crate::records::find(std::path::Path::new(&dir), worker)?.ok()?;
            let ended = record
                .is_none_or(|r| crate::js_json::truthy(r.get("endedAt").unwrap_or(&Value::Null)));
            Some((explicit.get(worker).cloned(), ended))
        };
        settle(tasks, crate::state::now_ms(), news)?
    } else {
        with_states(tasks)
    };
    valid(Some(&json!({"tasks": tasks, "gates": gates})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_tasks_settle_by_their_workers_news() {
        let run = |id: &str, worker: Option<&str>| {
            let mut t = json!({"id": id, "deps": [], "state": "running", "createdAt": "2026-01-01T00:00:00.000Z"});
            if let Some(w) = worker {
                t["worker"] = json!(w);
            }
            t
        };
        let tasks = vec![
            run("a", Some("w1")),
            run("b", Some("w2")),
            run("c", Some("w3")),
            run("d", None),
            json!({"id": "e", "deps": ["a"], "state": "pending"}),
        ];
        let news = |w: &str| -> Option<News> {
            Some(match w {
                "w1" => (Some(json!({"kind": "done", "message": "ok"})), false),
                "w2" => (Some(json!({"kind": "failed", "message": "broke"})), false),
                _ => (None, true),
            })
        };
        let now = crate::schema::iso_offset_ms("2026-01-01T01:00:00.000Z").unwrap();
        let out = settle(tasks, now, news).unwrap();
        let states: Vec<&str> = out.iter().map(|t| t["state"].as_str().unwrap()).collect();
        assert_eq!(states, ["succeeded", "failed", "failed", "ready", "ready"]);
        assert_eq!(out[1]["reason"], "broke");
        assert_eq!(out[2]["reason"], "ended without a report");
        assert_eq!(out[3]["startFailures"], 1);
    }
}
