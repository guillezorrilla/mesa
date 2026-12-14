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
use crate::state::{Change, change_json, read_json};
use crate::task_file::{is_live, valid, with_gates, with_states};

pub fn run(_command: &str, _matches: &ArgMatches) -> ExitCode {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match dispatch::argv().and_then(|args| dispatch::prelude(&args)) {
        Some(Step::Answered(code)) => code,
        Some(Step::Run(call)) => answer(&call).unwrap_or_else(|| crate::original::run(&argv)),
        None => crate::original::run(&argv),
    }
}

pub(super) fn answer(call: &Call) -> Option<ExitCode> {
    let file = crate::profile::path(call, "tasks")?;
    let file = Path::new(&file);
    match call.name.as_str() {
        "tasks" => list_tasks(call, file),
        "gates create" => {
            crate::checks::refuse(call).or_else(|| crate::task_create::gate(call, file))
        }
        "tasks create" => crate::task_create::task(call, file),
        "tasks show" => show_task(call, file),
        "tasks retry" | "tasks cancel" => crate::task_file::unknown(call, file, call.one("id")?),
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
    let option = call.one("option")?;
    let at = crate::state::now_iso();
    let resolved = change_json::<(Value, Option<Value>), (&str, String)>(file, |current| {
        let (Some((tasks, gates)), Some(current)) = (valid(current), current) else {
            return Change::Original;
        };
        let Some(i) = gates.iter().position(|g| g["id"] == id) else {
            return Change::Fail(("not_found", format!("no gate {id}; see mesa gates")));
        };
        let found = &gates[i];
        if let Some(when) = found.get("resolvedAt") {
            let when = when.as_str().unwrap_or_default();
            return Change::Fail(("usage", format!("gate {id} was resolved at {when}")));
        }
        let options: Vec<&str> = found["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !options.contains(&option) {
            let offered = options.join(", ");
            return Change::Fail(("usage", format!("gate {id} offers {offered}, not {option}")));
        }
        let mut gate = found.clone();
        gate["option"] = json!(option);
        gate["resolvedAt"] = json!(at);
        let mut next = current.clone();
        next["gates"][i] = gate.clone();
        let coordinator = tasks
            .iter()
            .find(|t| t["id"] == found["task"])
            .and_then(|t| t.get("coordinator").cloned());
        Change::Next(next, (gate, coordinator))
    })?;
    let (gate, coordinator) = match resolved {
        Ok(resolved) => resolved,
        Err((code, message)) => return Some(fail(call.json, code, &message)),
    };
    // report-delivery.ts `gate`: the resolution reported to where its coordinator reports now.
    if let Some(coordinator) = coordinator.as_ref().and_then(Value::as_str) {
        let sessions = crate::profile::path(call, "sessions")?;
        let mut records = crate::records::readable(Path::new(&sessions))?
            .into_iter()
            .map(Value::Object)
            .collect::<Vec<_>>();
        records.push(json!({"id": id, "parent": coordinator}));
        let now = crate::board_look::parents_now(&records);
        let parent = now
            .iter()
            .find(|(child, _)| child.as_str() == id)
            .and_then(|(_, p)| p.clone())
            .unwrap_or_else(|| coordinator.to_owned());
        let question = crate::untrusted::short(gate["question"].as_str()?, 2_000)?;
        let report = json!({"id": format!("{parent}:gate:{id}"), "parent": parent, "child": parent,
            "childName": format!("gate {id}"), "kind": "gate", "at": at, "message": question,
            "gate": id, "task": gate["task"], "option": crate::untrusted::short(option, 80)?});
        let ledger = crate::profile::path(call, "reports")?;
        let added = crate::report_ledger::change(Path::new(&ledger), |mut state| {
            let pending = state["pending"].as_array().cloned().unwrap_or_default();
            state["pending"] = json!(crate::report_ledger::add_report(&pending, report));
            Some((state, ()))
        })?;
        if let Err(message) = added {
            return Some(fail(call.json, "internal", &message));
        }
    }
    let text = format!("{id} resolved: {option}");
    Some(say_data(call.json, &gate, &text))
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
