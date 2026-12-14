//! Glue from the front door to `format`: the task graphs and their decision gates in the profile's
//! `tasks.json`, as core's tasks/tasks.ts and tasks/gates.ts read them. Every read and change
//! settles the file under its lock first (taskStore.change: running tasks by their workers' news),
//! which writes it when it changed. Lines name a task by its spec's first line (`firstLine`).
//! Advice from the Decision model on a gate with a coordinator is the original's.

use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;
use format::port::first_line;
use serde_json::{Value, json};

use crate::dispatch::{self, Call, Step};
use crate::output::{Failure, say_data};
use crate::state::{Change, change_json, read_json};
use crate::task_file::{is_live, valid, with_gates, with_states};

pub fn run(_command: &str, _matches: &ArgMatches) -> ExitCode {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match dispatch::step(&dispatch::args()) {
        Step::Answered(code) => code,
        // A task store change this port does not make yet is the original's.
        Step::Run(call) => answer(&call).unwrap_or_else(|| crate::original::run(&argv)),
    }
}

fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let file = crate::profile::path_of(call, "tasks");
    let file = Path::new(&file);
    let done = |r: Result<ExitCode, Failure>| Some(r.unwrap_or_else(|f| f.answer(json)));
    match call.name.as_str() {
        "tasks" => done(list_tasks(call, file)),
        "gates create" => {
            crate::checks::refuse(call).or_else(|| crate::task_create::gate(call, file))
        }
        "tasks create" => crate::task_create::task(call, file),
        "tasks show" => done(show_task(call, file)),
        "tasks retry" | "tasks cancel" => done(retry_or_cancel(call, file)),
        "gates" => done(list_gates(call, file)),
        "gates advise" => match advise(call, file) {
            Ok(Some(code)) => Some(code),
            Ok(None) => None,
            Err(failure) => Some(failure.answer(json)),
        },
        // gates resolve, the unit's one other command.
        _ => match resolve_gate(call, file) {
            Ok(Some(code)) => Some(code),
            Ok(None) => None,
            Err(failure) => Some(failure.answer(json)),
        },
    }
}

/// `line` in packages/cli/src/commands/tasks.ts.
fn task_line(t: &Value) -> String {
    let title = first_line(s(&t["spec"]).to_owned()).unwrap_or_default();
    format!(
        "{}  {}  {}  {title}",
        s(&t["id"]),
        s(&t["graph"]),
        s(&t["state"])
    )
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

/// The file's TaskFile issues as readJson's parseWith reports them.
fn invalid(file: &Path) -> Failure {
    let message = format!("{}: does not match the task graphs schema", file.display());
    Failure::new("invalid_config", message)
}

/// task-file.ts START_GRACE_MS and START_LIMIT.
const START_GRACE_MS: i64 = 30 * 60_000;
const START_LIMIT: i64 = 3;

/// task-file.ts `failedStart`: `task` back to waiting with one more failed start, or failed at
/// the limit.
fn failed_start(task: Value, why: &str) -> Value {
    let mut t = task.as_object().cloned().unwrap_or_default();
    t.shift_remove("startedAt");
    t.shift_remove("worker");
    let count = t.get("startFailures").and_then(Value::as_i64).unwrap_or(0) + 1;
    if count >= START_LIMIT {
        t.insert("state".into(), json!("failed"));
        t.insert(
            "reason".into(),
            json!(format!("start failed {count} times: {why}")),
        );
    } else {
        t.insert("state".into(), json!("pending"));
    }
    t.insert("startFailures".into(), json!(count));
    Value::Object(t)
}

/// task-file.ts `settle` with task-store.ts `newsOf`: each running task settled by its worker's
/// newest explicit report (keptReport) and ending, a claim past the grace with no worker a failed
/// start, then the waiting states worked out.
fn settle(call: &Call, tasks: Vec<Value>, now: i64) -> Result<Vec<Value>, Failure> {
    let sessions = crate::profile::path_of(call, "sessions");
    let mut explicit: Option<Value> = None;
    let mut out = Vec::with_capacity(tasks.len());
    for mut task in tasks {
        if task["state"] != "running" {
            out.push(task);
            continue;
        }
        let worker = s(&task["worker"]).to_owned();
        if worker.is_empty() {
            let since = task
                .get("startedAt")
                .or(task.get("createdAt"))
                .and_then(Value::as_str)
                .and_then(crate::schema::iso_ms);
            if since.is_some_and(|since| now - since > START_GRACE_MS) {
                task = failed_start(task, "its worker never opened");
            }
            out.push(task);
            continue;
        }
        // store.find: a record that does not read throws.
        let record = match crate::records::find(Path::new(&sessions), &worker) {
            Some(Ok(record)) => record,
            _ => {
                let message = format!("session {worker}'s record does not read");
                return Err(Failure::new("invalid_config", message));
            }
        };
        let ended = record
            .as_ref()
            .is_none_or(|r| crate::js_json::truthy(r.get("endedAt").unwrap_or(&Value::Null)));
        let explicit = match &explicit {
            Some(explicit) => explicit,
            None => explicit.insert(explicit_reports(call)?),
        };
        let report = &explicit[&worker];
        match report["kind"].as_str() {
            Some("done") => task["state"] = json!("succeeded"),
            Some("failed") => {
                task["state"] = json!("failed");
                task["reason"] = json!(s(&report["message"]));
            }
            _ if ended => {
                task["state"] = json!("failed");
                task["reason"] = json!("ended without a report");
            }
            _ => {}
        }
        out.push(task);
    }
    Ok(with_states(out))
}

/// The ledger's `explicit` reports by child (report-ledger.ts `explicit`), or why it does not read.
fn explicit_reports(call: &Call) -> Result<Value, Failure> {
    let file = crate::profile::path_of(call, "reports");
    match crate::report_ledger::read(Path::new(&file)) {
        Some(Ok(state)) => Ok(state.map_or(Value::Null, |s| s["explicit"].clone())),
        Some(Err(message)) => Err(Failure::new("invalid_config", message)),
        None => {
            let message = format!("{file}: does not match the child reports schema");
            Err(Failure::new("invalid_config", message))
        }
    }
}

/// task-store.ts `change`: under the file's lock, the file read through TaskFile and its running
/// tasks settled, then `f`'s next file written when its text differs.
fn change<R>(
    call: &Call,
    file: &Path,
    f: impl FnOnce(Vec<Value>, Vec<Value>) -> Result<(Vec<Value>, Vec<Value>, R), Failure>,
) -> Result<R, Failure> {
    let now = crate::state::now_ms();
    let changed = change_json::<R, Failure>(file, |current| {
        let Some((tasks, gates)) = valid(current) else {
            return Change::Fail(invalid(file));
        };
        let settled = settle(call, tasks, now).and_then(|tasks| f(tasks, gates));
        let (tasks, gates, result) = match settled {
            Ok(changed) => changed,
            Err(failure) => return Change::Fail(failure),
        };
        // parseWith puts each key in the schema's order.
        match valid(Some(&json!({"tasks": tasks, "gates": gates}))) {
            Some((tasks, gates)) => Change::Next(json!({"tasks": tasks, "gates": gates}), result),
            None => Change::Fail(invalid(file)),
        }
    });
    match changed {
        Some(result) => result,
        None => Err(match read_json(file) {
            None => Failure::new(
                "invalid_config",
                format!("{}: task graphs is not valid JSON", file.display()),
            ),
            Some(_) => {
                let lock = std::path::PathBuf::from(format!("{}.lock", file.display()));
                crate::state::locked_by("task graphs", &lock, "task graphs")
            }
        }),
    }
}

/// tasks.ts `read`: the tasks as they read (withGates) and every gate, settled.
fn read(call: &Call, file: &Path) -> Result<(Vec<Value>, Vec<Value>), Failure> {
    change(call, file, |tasks, gates| {
        let shown = (with_gates(&tasks, &gates), gates.clone());
        Ok((tasks, gates, shown))
    })
}

/// `mesa tasks`: the tasks as they read, oldest first, filtered by graph, coordinator and ready.
fn list_tasks(call: &Call, file: &Path) -> Result<ExitCode, Failure> {
    let (tasks, _) = read(call, file)?;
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
        tasks.iter().map(task_line).collect::<Vec<_>>().join("\n")
    };
    Ok(say_data(call.json, &json!({ "tasks": tasks }), &text))
}

/// `mesa tasks show`: one task with each dep's spec and state, the dep holding it, its gates.
fn show_task(call: &Call, file: &Path) -> Result<ExitCode, Failure> {
    let id = call.arg("id");
    let (tasks, gates) = read(call, file)?;
    let Some(task) = tasks.iter().find(|t| t["id"] == id) else {
        return Err(Failure::new(
            "not_found",
            format!("no task {id}; see mesa tasks"),
        ));
    };
    let dependencies: Vec<Value> = task["deps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|dep| tasks.iter().find(|t| t["id"] == *dep))
        .map(|d| json!({"id": d["id"], "spec": d["spec"], "state": d["state"]}))
        .collect();
    let holding = dependencies.iter().find(|d| d["state"] != "succeeded");
    let mut shown = task.as_object().cloned().unwrap_or_default();
    shown.insert("dependencies".into(), Value::Array(dependencies.clone()));
    if let Some(held) = holding.filter(|_| task["state"] == "pending" || task["state"] == "blocked")
    {
        shown.insert("heldBy".into(), held["id"].clone());
    }
    let own: Vec<Value> = gates.into_iter().filter(|g| g["task"] == id).collect();
    shown.insert("gates".into(), Value::Array(own.clone()));
    let mut lines = vec![task_line(task)];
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
        let title = first_line(s(&d["spec"]).to_owned()).unwrap_or_default();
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
    Ok(say_data(
        call.json,
        &Value::Object(shown),
        &lines.join("\n"),
    ))
}

/// tasks.ts `stateError`: a running task names its worker to stop; another its state.
fn state_error(task: &Value, verb: &str, wanted: &str) -> Failure {
    let id = s(&task["id"]);
    if task["state"] == "running" {
        let worker = task["worker"].as_str().unwrap_or("<worker>");
        let message = format!("task {id} is running; stop its worker first: mesa stop {worker}");
        return Failure::new("usage", message);
    }
    let message = format!(
        "{verb} takes a {wanted} task; {id} is {}",
        s(&task["state"])
    );
    Failure::new("usage", message)
}

/// tasks.ts `retry` and `cancel` through `update`: a failed or cancelled task back to waiting,
/// or a waiting one cancelled; returned as it reads.
fn retry_or_cancel(call: &Call, file: &Path) -> Result<ExitCode, Failure> {
    let id = call.arg("id");
    // task_file.rs's not_found for an unknown id (`change` below says it too).
    if let Some(code) = crate::task_file::unknown(call, file, id) {
        return Ok(code);
    }
    let retry = call.name == "tasks retry";
    let task = change(call, file, |tasks, gates| {
        let Some(found) = tasks.iter().find(|t| t["id"] == id).cloned() else {
            return Err(Failure::new(
                "not_found",
                format!("no task {id}; see mesa tasks"),
            ));
        };
        let mut next = found.clone();
        if retry {
            if found["state"] != "failed" && found["state"] != "cancelled" {
                return Err(state_error(&found, "retry", "failed or cancelled"));
            }
            if let Some(t) = next.as_object_mut() {
                for key in ["worker", "reason", "startFailures", "startedAt"] {
                    t.shift_remove(key);
                }
            }
            next["state"] = json!("pending");
        } else {
            if !crate::task_file::is_open(&found) {
                return Err(state_error(&found, "cancel", "pending or ready"));
            }
            next["state"] = json!("cancelled");
        }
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
        Ok((tasks, gates, shown))
    })?;
    let text = format!("{} {}", s(&task["id"]), s(&task["state"]));
    Ok(say_data(call.json, &task, &text))
}

/// gates.ts `list`: the open gates, `--task`'s only when given.
fn list_gates(call: &Call, file: &Path) -> Result<ExitCode, Failure> {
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
    Ok(say_data(call.json, &json!({ "gates": gates }), &text))
}

/// gates.ts `advise` of a gate whose task has no coordinator: its advice unavailable, saying why.
/// One with a coordinator asks the Decision model, which stays the original's (`Ok(None)`).
fn advise(call: &Call, file: &Path) -> Result<Option<ExitCode>, Failure> {
    let id = call.arg("id");
    let Some(gate) = open_gates(file)?.into_iter().find(|g| g["id"] == id) else {
        let message = format!("no open gate {id}; see mesa gates");
        return Err(Failure::new("not_found", message));
    };
    if gate.get("coordinator").is_some() {
        return Ok(None);
    }
    let (tasks, _) = peek(file)?;
    let title = match tasks.iter().find(|t| t["id"] == gate["task"]) {
        Some(task) => first_line(s(&task["spec"]).to_owned()).unwrap_or_default(),
        None => s(&gate["task"]).to_owned(),
    };
    let reason = "the task has no coordinator";
    let mut data = gate.as_object().cloned().unwrap_or_default();
    data.insert("title".into(), json!(title));
    let advice = json!({"status": "unavailable", "odds": [], "reason": reason});
    data.insert("advice".into(), advice);
    let text = format!("{id}  {}\nno advice: {reason}", s(&gate["question"]));
    Ok(Some(say_data(call.json, &Value::Object(data), &text)))
}

/// gates.ts `resolve`: open gate `id` resolved with one of its options, outside a Mesa window,
/// and its task's coordinator told through a `gate` report (reports.ts `gateReport`).
fn resolve_gate(call: &Call, file: &Path) -> Result<Option<ExitCode>, Failure> {
    let (id, option) = (call.arg("id"), call.arg("option"));
    let profile = crate::profile::current(call);
    let sessions = crate::profile::path_of(call, "sessions");
    // callerOf: store.find of the window's record throws when it does not read.
    let Some((_, in_window)) = crate::records::caller(&profile, Path::new(&sessions)) else {
        let message = "the record of this window's session does not read";
        return Err(Failure::new("invalid_config", message));
    };
    if in_window {
        let message = "only a person resolves a gate: run it outside a Mesa window or use the app";
        return Err(Failure::new("usage", message));
    }
    let at = crate::state::now_iso();
    let (gate, coordinator) = change(call, file, |tasks, gates| {
        let Some(found) = gates.iter().find(|g| g["id"] == id) else {
            return Err(Failure::new(
                "not_found",
                format!("no gate {id}; see mesa gates"),
            ));
        };
        if let Some(when) = found.get("resolvedAt") {
            let message = format!("gate {id} was resolved at {}", s(when));
            return Err(Failure::new("usage", message));
        }
        let options: Vec<&str> = found["options"]
            .as_array()
            .into_iter()
            .flatten()
            .map(s)
            .collect();
        if !options.contains(&option) {
            let message = format!("gate {id} offers {}, not {option}", options.join(", "));
            return Err(Failure::new("usage", message));
        }
        let mut resolved = found.clone();
        resolved["option"] = json!(option);
        resolved["resolvedAt"] = json!(at);
        let coordinator = tasks
            .iter()
            .find(|t| t["id"] == found["task"])
            .and_then(|t| t["coordinator"].as_str())
            .map(str::to_owned);
        let gates = gates
            .iter()
            .map(|g| {
                if g["id"] == id {
                    resolved.clone()
                } else {
                    g.clone()
                }
            })
            .collect();
        Ok((tasks, gates, (resolved, coordinator)))
    })?;
    if let Some(coordinator) = coordinator {
        report_gate(call, &gate, &coordinator)?;
    }
    let text = format!("{} resolved: {}", s(&gate["id"]), s(&gate["option"]));
    Ok(Some(say_data(call.json, &gate, &text)))
}

/// reports-service `gate`: a pending `gate` report to `coordinator`, or the session that
/// continues it now (parentNowOf), added to the ledger (report-ledger.ts `addGate`).
fn report_gate(call: &Call, gate: &Value, coordinator: &str) -> Result<(), Failure> {
    let sessions = crate::profile::path_of(call, "sessions");
    let records: Vec<Value> = crate::records::readable(Path::new(&sessions))
        .unwrap_or_default()
        .into_iter()
        .map(Value::Object)
        .collect();
    let id = s(&gate["id"]);
    let parent = crate::board_look::successor(&records, id, coordinator)
        .unwrap_or_else(|| coordinator.to_owned());
    // reports.ts MESSAGE_CHARS.
    let short = |text: &str, max| crate::untrusted::short(text, max).unwrap_or_default();
    let report = json!({
        "id": format!("{parent}:gate:{id}"),
        "parent": parent,
        "child": parent,
        "childName": format!("gate {id}"),
        "kind": "gate",
        "at": gate["resolvedAt"],
        "message": short(s(&gate["question"]), 2_000),
        "gate": id,
        "task": gate["task"],
        "option": short(s(&gate["option"]), 80),
    });
    let file = crate::profile::path_of(call, "reports");
    let added = crate::report_ledger::change(Path::new(&file), |mut state| {
        let pending = state["pending"].as_array().cloned().unwrap_or_default();
        state["pending"] = Value::Array(crate::report_ledger::add_report(&pending, report));
        Some((state, ()))
    });
    match added {
        Some(Ok(())) => Ok(()),
        Some(Err(message)) => Err(Failure::new("invalid_config", message)),
        None => {
            let message = format!("could not add the gate report to {file}");
            Err(Failure::internal(message))
        }
    }
}

/// taskStore `peek`: the file as last written, unsettled and without the lock.
fn peek(file: &Path) -> Result<(Vec<Value>, Vec<Value>), Failure> {
    let Some(current) = read_json(file) else {
        let message = format!("{}: task graphs is not valid JSON", file.display());
        return Err(Failure::new("invalid_config", message));
    };
    valid(current.as_ref()).ok_or_else(|| invalid(file))
}

/// `open` in tasks/gates.ts: the unresolved gates on tasks not over, read without the lock, each
/// with its task's coordinator.
fn open_gates(file: &Path) -> Result<Vec<Value>, Failure> {
    let (tasks, gates) = peek(file)?;
    Ok(gates
        .into_iter()
        .filter_map(|mut g| {
            let task = tasks.iter().find(|t| t["id"] == g["task"])?;
            if g.get("resolvedAt").is_some() || !is_live(task) {
                return None;
            }
            if let Some(c) = task.get("coordinator").filter(|c| *c != "") {
                g["coordinator"] = c.clone();
            }
            Some(g)
        })
        .collect())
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
    fn a_failed_start_waits_again_until_the_third() {
        let task = json!({"id": "t", "state": "running", "worker": "w", "startedAt": "x"});
        let once = failed_start(task, "gone");
        assert_eq!(once["state"], "pending");
        assert_eq!(once["startFailures"], 1);
        assert!(once.get("worker").is_none() && once.get("startedAt").is_none());
        let third = failed_start(json!({"state": "running", "startFailures": 2}), "gone");
        assert_eq!(third["state"], "failed");
        assert_eq!(third["reason"], "start failed 3 times: gone");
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
