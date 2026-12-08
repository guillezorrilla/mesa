//! Glue from the front door to `format`: the task graphs and their decision gates in the profile's
//! `tasks.json`, as core's tasks/tasks.ts and tasks/gates.ts read them. Listing and showing tasks
//! settle the file under its lock (taskStore.change), which writes it when it changed; a task
//! still running, whose worker's news settles it, a file that does not validate, a held lock, and
//! every change goes to the original. Lines name a task by its spec's first line (`firstLine`).

use std::path::Path;
use std::process::ExitCode;

use clap::ArgMatches;
use format::port::first_line;
use serde_json::{Map, Value, json};

use crate::dispatch::{self, Call, Step};
use crate::output::{fail, say_data, usage_error};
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
    let file = file.as_object()?;
    if file.keys().any(|k| k != "tasks" && k != "gates") {
        return None;
    }
    let list = |key: &str, shape: &[Field]| -> Option<Vec<Value>> {
        match file.get(key) {
            None => Some(Vec::new()),
            Some(items) => items.as_array()?.iter().map(|i| object(i, shape)).collect(),
        }
    };
    Some((list("tasks", TASK)?, list("gates", GATE)?))
}

/// A field of a strict schema: its name, whether it may be missing, and its kind.
type Field = (&'static str, bool, Kind);

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Texts,
    Time,
    State,
    Count,
}

const TASK: &[Field] = &[
    ("id", false, Kind::Text),
    ("spec", false, Kind::Text),
    ("graph", false, Kind::Text),
    ("deps", false, Kind::Texts),
    ("state", false, Kind::State),
    ("coordinator", true, Kind::Text),
    ("createdAt", false, Kind::Time),
    ("startedAt", true, Kind::Time),
    ("worker", true, Kind::Text),
    ("reason", true, Kind::Text),
    ("startFailures", true, Kind::Count),
];

const GATE: &[Field] = &[
    ("id", false, Kind::Text),
    ("task", false, Kind::Text),
    ("question", false, Kind::Text),
    ("options", false, Kind::Texts),
    ("by", true, Kind::Text),
    ("at", false, Kind::Time),
    ("option", true, Kind::Text),
    ("resolvedAt", true, Kind::Time),
];

/// A strict object of `shape`, its keys in the shape's order, as zod returns it.
fn object(value: &Value, shape: &[Field]) -> Option<Value> {
    let given = value.as_object()?;
    if given
        .keys()
        .any(|k| !shape.iter().any(|(name, ..)| name == k))
    {
        return None;
    }
    let mut out = Map::new();
    for (name, optional, kind) in shape {
        match given.get(*name) {
            None if *optional => {}
            None => return None,
            Some(v) if fits(v, *kind) => {
                out.insert((*name).into(), v.clone());
            }
            Some(_) => return None,
        }
    }
    Some(Value::Object(out))
}

fn fits(v: &Value, kind: Kind) -> bool {
    match kind {
        Kind::Text => v.is_string(),
        Kind::Texts => v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
        Kind::Time => v.as_str().is_some_and(iso_datetime),
        Kind::State => v.as_str().is_some_and(|s| {
            [
                "pending",
                "ready",
                "running",
                "blocked",
                "succeeded",
                "failed",
                "cancelled",
            ]
            .contains(&s)
        }),
        Kind::Count => {
            v.as_u64().is_some_and(|n| n > 0)
                && v.as_f64().is_some_and(|f| f < 9_007_199_254_740_992.0)
        }
    }
}

/// zod's `z.iso.datetime()`: `YYYY-MM-DDTHH:MM:SS[.fraction]Z` with a real calendar date.
fn iso_datetime(s: &str) -> bool {
    let b = s.as_bytes();
    let digits = |r: std::ops::Range<usize>| {
        b.get(r.clone())
            .is_some_and(|d| d.iter().all(u8::is_ascii_digit))
    };
    let num =
        |r: std::ops::Range<usize>| s.get(r).and_then(|d| d.parse::<u32>().ok()).unwrap_or(99);
    if b.len() < 20
        || !digits(0..4)
        || b[4] != b'-'
        || !digits(5..7)
        || b[7] != b'-'
        || !digits(8..10)
    {
        return false;
    }
    if b[10] != b'T'
        || !digits(11..13)
        || b[13] != b':'
        || !digits(14..16)
        || b[16] != b':'
        || !digits(17..19)
    {
        return false;
    }
    let (year, month, day) = (num(0..4), num(5..7), num(8..10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    let rest = &s[19..];
    let fraction_ok = match rest.strip_suffix('Z') {
        Some("") => true,
        Some(f) => f
            .strip_prefix('.')
            .is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit())),
        None => false,
    };
    (1..=days).contains(&day)
        && num(11..13) < 24
        && num(14..16) < 60
        && num(17..19) < 60
        && fraction_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datetimes_as_zod_reads_them() {
        assert!(iso_datetime("2026-12-08T17:46:25.237Z"));
        assert!(iso_datetime("2024-02-29T00:00:00Z"));
        assert!(!iso_datetime("2025-02-29T00:00:00Z"));
        assert!(!iso_datetime("2026-12-08T17:46Z"));
        assert!(!iso_datetime("2026-12-08T24:00:00Z"));
        assert!(!iso_datetime("2026-12-08T17:46:25.Z"));
        assert!(!iso_datetime("2026-12-08T17:46:25+01:00"));
    }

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
    fn a_strict_object_refuses_unknown_keys_and_orders_its_own() {
        let task = json!({"state": "ready", "deps": [], "graph": "g", "spec": "s", "id": "t", "createdAt": "2026-01-01T00:00:00.000Z"});
        let shaped = object(&task, TASK)
            .map(|t| t.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()));
        assert_eq!(
            shaped.flatten().unwrap_or_default(),
            ["id", "spec", "graph", "deps", "state", "createdAt"]
        );
        assert!(object(&json!({"id": "t", "extra": 1}), TASK).is_none());
    }
}
