//! Glue from the front door to `format`: the task graphs and their decision gates in the profile's
//! `tasks.json`, as core's tasks/tasks.ts and tasks/gates.ts read them. Listing and showing tasks
//! settle the file under its lock (taskStore.change), which writes it when it changed; a task
//! still running, whose worker's news settles it, a file that does not validate, a held lock, and
//! every change goes to the original. Lines name a task by its spec's first line (`firstLine`).

use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;
use format::port::first_line;
use serde_json::{Value, json};

use crate::dispatch::{self, Call, Step};
use crate::output::{fail, say_data, usage_error};
use crate::schema::{Enum, Time, def, int, list, obj, opt, parse, text};
use crate::state::{Change, change_json, read_json};

pub fn run(_command: &str, _matches: &ArgMatches) -> ExitCode {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match dispatch::argv().and_then(|args| dispatch::prelude(&args)) {
        Some(Step::Answered(code)) => code,
        Some(Step::Run(call)) => answer(&call).unwrap_or_else(|| crate::original::run(&argv)),
        None => crate::original::run(&argv),
    }
}

fn answer(call: &Call) -> Option<ExitCode> {
    let file = crate::profile::path(call, "tasks")?;
    let file = Path::new(&file);
    match call.name.as_str() {
        "tasks" => list_tasks(call, file),
        "gates create" => crate::checks::refuse(call),
        "tasks show" => show_task(call, file),
        "tasks retry" | "tasks cancel" => {
            let id = call.one("id")?;
            let unknown = change_json::<(), String>(file, |current| match valid(current) {
                Some((tasks, _)) if !tasks.iter().any(|t| t["id"] == id) => {
                    Change::Fail(format!("no task {id}; see mesa tasks"))
                }
                _ => Change::Original,
            })?;
            unknown
                .err()
                .map(|message| fail(call.json, "not_found", &message))
        }
        "gates" => {
            let task = call.values.value("task");
            let gates: Vec<Value> = open_gates(file)?
                .into_iter()
                .filter(|g| task.is_none_or(|t| g["task"] == t))
                .collect();
            let text = if gates.is_empty() {
                "no open gates".to_owned()
            } else {
                gates.iter().map(gate_line).collect::<Vec<_>>().join("\n")
            };
            Some(say_data(call.json, &json!({ "gates": gates }), &text))
        }
        "gates advise" => {
            let id = call.one("id")?;
            if open_gates(file)?.iter().any(|g| g["id"] == id) {
                return None;
            }
            Some(fail(
                call.json,
                "not_found",
                &format!("no open gate {id}; see mesa gates"),
            ))
        }
        "gates resolve" => resolve_gate(call, file),
        _ => None,
    }
}

/// `line` in packages/cli/src/commands/tasks.ts.
fn task_line(t: &Value) -> Option<String> {
    let title = first_line(t["spec"].as_str()?.to_owned()).ok()?;
    Some(format!(
        "{}  {}  {}  {title}",
        s(&t["id"]),
        s(&t["graph"]),
        s(&t["state"])
    ))
}

/// `line` in packages/cli/src/commands/gates.ts.
fn gate_line(g: &Value) -> String {
    let options: Vec<&str> = g["options"]
        .as_array()
        .into_iter()
        .flatten()
        .map(s)
        .collect();
    format!(
        "{}  {}  {}  [{}]",
        s(&g["id"]),
        s(&g["task"]),
        s(&g["question"]),
        options.join(", ")
    )
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// `mesa tasks`: the tasks as they read, oldest first, filtered by graph, coordinator and ready.
fn list_tasks(call: &Call, file: &Path) -> Option<ExitCode> {
    let (tasks, _) = settled(file)?;
    let graph = call.values.value("graph");
    let coordinator = call.values.value("coordinator");
    let ready = call.values.given("ready");
    let tasks: Vec<Value> = tasks
        .into_iter()
        .filter(|t| {
            graph.is_none_or(|g| t["graph"] == g)
                && coordinator.is_none_or(|c| t.get("coordinator").is_some_and(|v| v == c))
                && (!ready || t["state"] == "ready")
        })
        .collect();
    let text = if tasks.is_empty() {
        "no tasks".to_owned()
    } else {
        tasks
            .iter()
            .map(task_line)
            .collect::<Option<Vec<_>>>()?
            .join("\n")
    };
    Some(say_data(call.json, &json!({ "tasks": tasks }), &text))
}

/// `mesa tasks show`: one task with each dep's spec and state, the dep holding it, its gates.
fn show_task(call: &Call, file: &Path) -> Option<ExitCode> {
    let id = call.one("id")?;
    let (tasks, gates) = settled(file)?;
    let Some(task) = tasks.iter().find(|t| t["id"] == id) else {
        return Some(fail(
            call.json,
            "not_found",
            &format!("no task {id}; see mesa tasks"),
        ));
    };
    let dependencies: Vec<Value> = task["deps"]
        .as_array()?
        .iter()
        .filter_map(|dep| tasks.iter().find(|t| t["id"] == *dep))
        .map(|d| json!({"id": d["id"], "spec": d["spec"], "state": d["state"]}))
        .collect();
    let holding = dependencies.iter().find(|d| d["state"] != "succeeded");
    let mut shown = task.as_object()?.clone();
    shown.insert("dependencies".into(), Value::Array(dependencies.clone()));
    if let Some(held) = holding.filter(|_| task["state"] == "pending" || task["state"] == "blocked")
    {
        shown.insert("heldBy".into(), held["id"].clone());
    }
    let own: Vec<Value> = gates.into_iter().filter(|g| g["task"] == id).collect();
    shown.insert("gates".into(), Value::Array(own.clone()));
    let mut lines = vec![task_line(task)?];
    for (key, label) in [("reason", "  reason: "), ("worker", "  worker: ")] {
        if let Some(v) = shown
            .get(key)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
        {
            lines.push(format!("{label}{v}"));
        }
    }
    if let Some(held) = shown.get("heldBy").and_then(Value::as_str) {
        lines.push(format!("  held by {held}"));
    }
    for d in &dependencies {
        let title = first_line(s(&d["spec"]).to_owned()).ok()?;
        lines.push(format!(
            "  waits on {} {}  {title}",
            s(&d["id"]),
            s(&d["state"])
        ));
    }
    for g in &own {
        let state = match g.get("resolvedAt") {
            Some(_) => format!("resolved: {}", s(&g["option"])),
            None => "open".to_owned(),
        };
        lines.push(format!(
            "  gate {} {state}  {}",
            s(&g["id"]),
            s(&g["question"])
        ));
    }
    Some(say_data(
        call.json,
        &Value::Object(shown),
        &lines.join("\n"),
    ))
}

/// `mesa gates resolve` for a gate the file does not have; a person resolves it outside a window.
fn resolve_gate(call: &Call, file: &Path) -> Option<ExitCode> {
    let id = call.one("id")?;
    if let Some(window) = crate::profile::window_id() {
        // callerOf reads this profile's record of the window's session, which may not read.
        let profile = crate::profile::name(call)?;
        let window_profile = std::env::var("MESA_PROFILE").unwrap_or_else(|_| profile.clone());
        if window_profile == profile && crate::profile::has_record(call, &window)? {
            return None;
        }
        return Some(usage_error(
            call.json,
            "only a person resolves a gate: run it outside a Mesa window or use the app",
        ));
    }
    let unknown = change_json::<(), String>(file, |current| match valid(current) {
        Some((_, gates)) if !gates.iter().any(|g| g["id"] == id) => {
            Change::Fail(format!("no gate {id}; see mesa gates"))
        }
        _ => Change::Original,
    })?;
    unknown
        .err()
        .map(|message| fail(call.json, "not_found", &message))
}

/// The tasks as they read (withGates) and every gate, after the store's settling read: under the
/// lock, the file written back with each waiting task's state worked out (withStates).
fn settled(file: &Path) -> Option<(Vec<Value>, Vec<Value>)> {
    let read = change_json::<_, ()>(file, |current| match valid(current) {
        Some((tasks, gates)) if !tasks.iter().any(|t| t["state"] == "running") => {
            let tasks = with_states(tasks);
            let shown = with_gates(&tasks, &gates);
            let next = json!({"tasks": tasks, "gates": gates});
            Change::Next(next, (shown, gates))
        }
        _ => Change::Original,
    })?;
    read.ok()
}

/// `open` in tasks/gates.ts: the unresolved gates on tasks not over, read without the lock, each
/// with its task's coordinator.
fn open_gates(file: &Path) -> Option<Vec<Value>> {
    let (tasks, gates) = valid(read_json(file)?.as_ref())?;
    Some(
        gates
            .into_iter()
            .filter_map(|mut g| {
                let task = tasks.iter().find(|t| t["id"] == g["task"])?;
                if g.get("resolvedAt").is_some() || !is_live(task) {
                    return None;
                }
                if let Some(c) = task.get("coordinator").filter(|c| *c != "") {
                    g.as_object_mut()?.insert("coordinator".into(), c.clone());
                }
                Some(g)
            })
            .collect(),
    )
}

fn is_open(t: &Value) -> bool {
    t["state"] == "pending" || t["state"] == "ready"
}

fn is_live(t: &Value) -> bool {
    is_open(t) || t["state"] == "running"
}

/// `withStates`: a waiting task is ready when every dep before it succeeded, else pending.
fn with_states(tasks: Vec<Value>) -> Vec<Value> {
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
fn with_gates(tasks: &[Value], gates: &[Value]) -> Vec<Value> {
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
fn valid(file: Option<&Value>) -> Option<(Vec<Value>, Vec<Value>)> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_tasks_follow_their_deps_and_gates_block_live_ones() {
        let tasks = with_states(vec![
            json!({"id": "a", "deps": [], "state": "succeeded"}),
            json!({"id": "b", "deps": ["a"], "state": "pending"}),
            json!({"id": "c", "deps": ["b"], "state": "ready"}),
        ]);
        let states: Vec<&str> = tasks.iter().map(|t| s(&t["state"])).collect();
        assert_eq!(states, ["succeeded", "ready", "pending"]);
        let gated = with_gates(&tasks, &[json!({"task": "b"}), json!({"task": "a"})]);
        assert_eq!(gated[1]["state"], "blocked");
        assert_eq!(gated[0]["state"], "succeeded");
    }

    #[test]
    fn a_task_file_refuses_unknown_keys_and_orders_its_own() {
        let task = json!({"state": "ready", "deps": [], "graph": "g", "spec": "s", "id": "t", "createdAt": "2026-01-01T00:00:00.000Z"});
        let (tasks, gates) = valid(Some(&json!({"tasks": [task]}))).unwrap_or_default();
        let keys: Vec<&String> = tasks[0]
            .as_object()
            .map(|o| o.keys().collect())
            .unwrap_or_default();
        assert_eq!(keys, ["id", "spec", "graph", "deps", "state", "createdAt"]);
        assert!(gates.is_empty());
        assert!(valid(Some(&json!({"tasks": [{"id": "t", "extra": 1}]}))).is_none());
        assert!(valid(Some(&json!({"tasks": [{"id": "t"}]}))).is_none());
    }
}
