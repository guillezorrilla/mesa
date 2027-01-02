//! Glue from the front door to `format`: the task graphs and their decision gates in the profile's
//! `tasks.json`, as core's tasks/tasks.ts and tasks/gates.ts read them. Every read and change
//! settles the file under its lock first (taskStore.change: running tasks by their workers' news),
//! which writes it when it changed. Lines name a task by its spec's first line (`firstLine`).
//! Advice on a gate is tasks/gate_advice.rs's.

use std::path::Path;
use std::process::ExitCode;

use format::port::first_line;
use serde_json::{Value, json};

use crate::cli::dispatch::{self, Call, Step};
use crate::cli::output::{Failure, say_data};
use crate::sessions::board::successors::Coordinates;
use crate::shared::formats::schema::js_trim;
use crate::shared::state::{Change, change_json, change_json_now, read_json};
use crate::tasks::file::{is_live, valid, with_gates};

pub fn run(_command: &str) -> ExitCode {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match dispatch::step(&dispatch::args()) {
        Step::Answered(code) => code,
        Step::Run(call) => crate::profile::managed::receipt::after(&call, answer(&call))
            .unwrap_or_else(|| crate::cli::unanswered::run(&argv)),
    }
}

pub(crate) fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let file = crate::profile::context::path_of(call, "tasks");
    let file = Path::new(&file);
    let done = |r: Result<ExitCode, Failure>| Some(r.unwrap_or_else(|f| f.answer(json)));
    match call.name.as_str() {
        "tasks" => done(list_tasks(call, file)),
        "gates create" => {
            crate::cli::checks::refuse(call).or_else(|| crate::tasks::create::gate(call, file))
        }
        "tasks create" => crate::tasks::create::task(call, file),
        "tasks pins" => super::pins::answer(call, file),
        "tasks show" => done(show_task(call, file)),
        "tasks evidence" => done(
            super::criteria::attach(call, call.arg("id"), call.arg("results"))
                .and_then(|_| show_task(call, file)),
        ),
        "tasks retry" | "tasks cancel" => crate::tasks::file::unknown(call, file, call.arg("id")),
        "gates" => done(list_gates(call, file)),
        "gates advise" => crate::tasks::gate_advice::answer(call),
        // gates resolve, the unit's one other command.
        _ => done(resolve_gate(call, file)),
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

/// task-store.ts `change`: under the file's lock, the file read through TaskFile and its running
/// tasks settled, then `f`'s next file written when its text differs.
pub(crate) fn change<R>(
    call: &Call,
    file: &Path,
    f: impl FnOnce(Vec<Value>, Vec<Value>) -> Result<(Vec<Value>, Vec<Value>, R), Failure>,
) -> Result<R, Failure> {
    let changed = change_json::<R, Failure>(file, |current| match next(call, file, current, f) {
        Ok((next, result)) => Change::Next(next, result),
        Err(failure) => Change::Fail(failure),
    });
    match changed {
        Some(result) => result,
        None => Err(crate::profile::fresh::unchanged(file)),
    }
}

/// The file after `current`, its running tasks settled and then changed by `f`, and `f`'s result.
fn next<R>(
    call: &Call,
    file: &Path,
    current: Option<&Value>,
    f: impl FnOnce(Vec<Value>, Vec<Value>) -> Result<(Vec<Value>, Vec<Value>, R), Failure>,
) -> Result<(Value, R), Failure> {
    let (tasks, gates) = valid(current).ok_or_else(|| invalid(file))?;
    let tasks = crate::tasks::file::settle(call, tasks)?;
    let (tasks, gates, result) = f(tasks, gates)?;
    // parseWith puts each key in the schema's order.
    let (tasks, gates) =
        valid(Some(&crate::tasks::file::next_file(tasks, gates))).ok_or_else(|| invalid(file))?;
    Ok((json!({"tasks": tasks, "gates": gates}), result))
}

/// The tasks as they read (withGates) and every gate.
type Seen = (Vec<Value>, Vec<Value>);

fn seen(tasks: Vec<Value>, gates: Vec<Value>) -> Result<(Vec<Value>, Vec<Value>, Seen), Failure> {
    let seen = (with_gates(&tasks, &gates), gates.clone());
    Ok((tasks, gates, seen))
}

/// `read` that takes no lock and writes nothing, and whether settling changed anything.
pub(crate) fn look(call: &Call, file: &Path) -> Result<(Seen, bool), Failure> {
    let current = read_json(file).ok_or_else(|| crate::profile::fresh::unread(file))?;
    let (next, seen) = next(call, file, current.as_ref(), seen)?;
    let news = current.is_some_and(|current| current != next);
    Ok((seen, news))
}

/// tasks.ts `read`: the tasks as they read and every gate, settled. What settled is saved, unless
/// another process holds the file: a read waits for no lock.
pub(crate) fn read(call: &Call, file: &Path) -> Result<Seen, Failure> {
    let (shown, news) = look(call, file)?;
    if !news {
        return Ok(shown);
    }
    let saved =
        change_json_now::<Seen, Failure>(file, |current| match next(call, file, current, seen) {
            Ok((next, seen)) => Change::Next(next, seen),
            Err(failure) => Change::Fail(failure),
        });
    saved.unwrap_or(Ok(shown))
}

/// `mesa tasks`: the tasks as they read, oldest first, filtered by graph, coordinator and ready.
/// Inside a Mesa window, without `--full`, each is a short row, and without `--all` only the
/// caller's open ones (#1447): a coordinator reads its own few, not every graph's specs.
fn list_tasks(call: &Call, file: &Path) -> Result<ExitCode, Failure> {
    let (tasks, _) = read(call, file)?;
    let graph = call.values.value("graph");
    let window = crate::profile::context::window_id().filter(|_| !call.values.given("full"));
    let mine = window.as_deref().filter(|_| !call.values.given("all"));
    let coordinator = call.values.value("coordinator").or(mine);
    let ready = call.values.given("ready");
    let coordinates = coordinator.map(|c| Coordinates::of(call, c)).transpose()?;
    let visible = |t: &Value| {
        graph.is_none_or(|g| t["graph"] == g)
            && coordinates.as_ref().is_none_or(|c| c.task(t))
            && (mine.is_none() || !super::file::is_closed(t))
            && (!ready || super::file::is_open(t))
    };
    let tasks: Vec<Value> = super::verification::for_display(call, tasks, visible)
        .into_iter()
        .filter(visible)
        .collect();
    let tasks = if ready {
        crate::bots::items::findings::ready(call, tasks)?
    } else {
        tasks
    };
    let tasks: Vec<Value> = match window {
        Some(_) => tasks.iter().map(short_row).collect(),
        None => tasks,
    };
    let text = if tasks.is_empty() {
        "no tasks".to_owned()
    } else {
        tasks.iter().map(task_line).collect::<Vec<_>>().join("\n")
    };
    Ok(say_data(call.json, &json!({ "tasks": tasks }), &text))
}

/// A task as a coordinator's window lists it: its spec's first line, 120 characters at most.
fn short_row(t: &Value) -> Value {
    let spec: String = first_line(s(&t["spec"]).to_owned())
        .unwrap_or_default()
        .chars()
        .take(120)
        .collect();
    json!({"id": t["id"], "graph": t["graph"], "state": t["state"], "deps": t["deps"], "worker": t["worker"], "spec": spec})
}

/// `mesa tasks show`: one task with each dep's spec and state, the dep holding it, its gates.
fn show_task(call: &Call, file: &Path) -> Result<ExitCode, Failure> {
    let id = call.arg("id");
    let (tasks, gates) = read(call, file)?;
    // The dependencies are displayed too, so their own prerequisites affect this view.
    let shown_deps = tasks
        .iter()
        .find(|t| t["id"] == id)
        .and_then(|t| t["deps"].as_array())
        .cloned()
        .unwrap_or_default();
    let tasks = super::verification::for_display(call, tasks, |t| {
        t["id"] == id || shown_deps.contains(&t["id"])
    });
    let Some(task) = tasks.iter().find(|t| t["id"] == id) else {
        return Err(Failure::new(
            "not_found",
            format!("no task {id}; see mesa tasks"),
        ));
    };
    let deps: Vec<&Value> = task["deps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|dep| tasks.iter().find(|t| t["id"] == *dep))
        .collect();
    let holding = deps.iter().find(|d| !super::criteria::releases(d));
    let dependencies: Vec<Value> = deps
        .iter()
        .map(|d| {
            let mut dep = json!({"id": d["id"], "spec": d["spec"], "state": d["state"]});
            if d["checksPending"] == true {
                dep["checksPending"] = json!(true);
            }
            dep
        })
        .collect();
    let mut shown = task.as_object().cloned().unwrap_or_default();
    shown.insert("dependencies".into(), Value::Array(dependencies.clone()));
    // An agent may not read its own id, and has to know whether the task it was sent is its own.
    let window = crate::profile::context::window_id();
    let yours = window.as_ref().map(|id| task["worker"] == id.as_str());
    if let Some(yours) = yours {
        shown.insert("yours".into(), json!(yours));
    }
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
    if yours == Some(true) {
        lines.push("  yours: you are its worker".into());
    }
    if let Some(held) = shown.get("heldBy").and_then(Value::as_str) {
        lines.push(format!("  held by {held}"));
    }
    let shown_text = |v: &Value| crate::shared::text::untrusted::seen(s(v)).replace('\n', "\\n");
    for (i, row) in task["criteria"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let required = if row["required"] == true {
            "required"
        } else {
            "optional"
        };
        lines.push(format!(
            "  {}. {} ({required} {}) {}",
            i + 1,
            s(&row["status"]),
            s(&row["kind"]),
            shown_text(&row["text"])
        ));
        if let Some(e) = row.get("evidence") {
            lines.push(format!(
                "     {} by {} at {}: {} ({})",
                s(&e["result"]),
                shown_text(&e["by"]),
                s(&e["revision"]),
                shown_text(&e["assertion"]),
                shown_text(&e["source"])
            ));
        }
    }
    for a in task["attempts"].as_array().into_iter().flatten() {
        let reason = a["reason"]
            .as_str()
            .map(|r| format!(": {r}"))
            .unwrap_or_default();
        lines.push(format!(
            "  attempt {} {}{reason} ({})",
            s(&a["worker"]),
            s(&a["state"]),
            s(&a["endedAt"])
        ));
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
/// gates.ts `resolve`: open gate `id` resolved with one of its options, outside a Mesa window,
/// and its task's coordinator told through a `gate` report (reports.ts `gateReport`).
fn resolve_gate(call: &Call, file: &Path) -> Result<ExitCode, Failure> {
    let own_words = call.values.given("own-words");
    let gate = resolved(call, file, call.arg("id"), call.arg("option"), own_words)?;
    let text = format!("{} resolved: {}", s(&gate["id"]), s(&gate["option"]));
    Ok(say_data(call.json, &gate, &text))
}

/// Gate `id` resolved with `option`, which with `own_words` need be none of those it offers.
pub(crate) fn resolved(
    call: &Call,
    file: &Path,
    id: &str,
    option: &str,
    own_words: bool,
) -> Result<Value, Failure> {
    let option = js_trim(option);
    let own_words = own_words && !option.is_empty();
    let profile = crate::profile::context::current(call);
    let sessions = crate::profile::context::path_of(call, "sessions");
    // callerOf: store.find of the window's record throws when it does not read.
    let Some((_, in_window)) =
        crate::sessions::record::store::caller(&profile, Path::new(&sessions))
    else {
        let message = "the record of this window's session does not read";
        return Err(Failure::new("invalid_config", message));
    };
    if in_window {
        let message = "only a person resolves a gate: run it outside a Mesa window or use the app";
        return Err(Failure::new("usage", message));
    }
    let at = crate::shared::state::now_iso();
    let (gate, task) = change(call, file, |tasks, gates| {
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
        if !own_words && !options.contains(&option) {
            let message = format!("gate {id} offers {}, not {option}", options.join(", "));
            return Err(Failure::new("usage", message));
        }
        let mut resolved = found.clone();
        resolved["option"] = json!(option);
        resolved["resolvedAt"] = json!(at);
        let task = tasks.iter().find(|t| t["id"] == found["task"]).cloned();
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
        Ok((tasks, gates, (resolved, task.unwrap_or_default())))
    })?;
    // A bot's item outlives the Home that planned it: who opened the gate is told, or its Home now.
    let coordinator = crate::bots::items::asker_of(call, &task, &gate["by"])?
        .or_else(|| task["coordinator"].as_str().map(str::to_owned));
    if let Some(coordinator) = coordinator {
        report_gate(call, &gate, &coordinator)?;
    }
    Ok(gate)
}

/// reports-service `gate`: a pending `gate` report to `coordinator`, or the session that
/// continues it now (parentNowOf), added to the ledger (report-ledger.ts `addGate`).
fn report_gate(call: &Call, gate: &Value, coordinator: &str) -> Result<(), Failure> {
    let sessions = crate::profile::context::path_of(call, "sessions");
    let records: Vec<Value> = crate::sessions::record::store::readable(Path::new(&sessions))
        .unwrap_or_default()
        .into_iter()
        .map(Value::Object)
        .collect();
    let id = s(&gate["id"]);
    let parent = crate::sessions::board::successors::successor(&records, id, coordinator)
        .unwrap_or_else(|| coordinator.to_owned());
    // reports.ts MESSAGE_CHARS.
    let short =
        |text: &str, max| crate::shared::text::untrusted::short(text, max).unwrap_or_default();
    let offered = gate["options"].as_array();
    let mut report = json!({
        "id": format!("{parent}:gate:{id}"),
        "parent": parent,
        "child": parent,
        "childName": format!("gate {id}"),
        "kind": "gate",
        "at": gate["resolvedAt"],
        "message": short(s(&gate["question"]), 2_000),
        "gate": id,
        "task": gate["task"],
        "option": short(s(&gate["option"]), 2_000),
    });
    if !offered.is_some_and(|all| all.contains(&gate["option"])) {
        report["ownWords"] = json!(true);
    }
    let file = crate::profile::context::path_of(call, "reports");
    let added = crate::reports::ledger::change(Path::new(&file), |mut state| {
        let pending = state["pending"].as_array().cloned().unwrap_or_default();
        state["pending"] = Value::Array(crate::reports::ledger::add_report(&pending, report));
        Some((state, ()))
    });
    match added {
        Some(Ok(())) => Ok(()),
        Some(Err(message)) => Err(Failure::new("invalid_config", message)),
        None => Err(crate::profile::fresh::unchanged(Path::new(&file))),
    }
}

/// taskStore `peek`: the file as last written, unsettled and without the lock.
pub(crate) fn peek(file: &Path) -> Result<(Vec<Value>, Vec<Value>), Failure> {
    let Some(current) = read_json(file) else {
        let message = format!("{}: task graphs is not valid JSON", file.display());
        return Err(Failure::new("invalid_config", message));
    };
    valid(current.as_ref()).ok_or_else(|| invalid(file))
}

/// `open` in tasks/gates.ts: the unresolved gates on tasks not over, read without the lock, each
/// with its task's coordinator.
pub(crate) fn open_gates(file: &Path) -> Result<Vec<Value>, Failure> {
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
    use crate::tasks::file::with_states;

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
        let once = crate::tasks::file::failed_start(&task, "gone");
        assert_eq!(once["state"], "pending");
        assert_eq!(once["startFailures"], 1);
        assert!(once.get("worker").is_none() && once.get("startedAt").is_none());
        let third = crate::tasks::file::failed_start(
            &json!({"state": "running", "startFailures": 2}),
            "gone",
        );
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
