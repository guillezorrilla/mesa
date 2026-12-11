//! `tasks create` and `gates create` (tasks/tasks.ts, tasks/gates.ts): a new task or decision gate
//! written to the profile's `tasks.json` under its lock, with a fresh short id and the time. The
//! Caller's session (a Mesa window) and a named --coordinator are read from the session records;
//! with a window, or with any record, the original decides. A running task, whose worker's news
//! settles it first, goes to the original too.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};
use crate::state::{Change, change_json, now_iso};
use crate::task_file::{is_live, valid, with_states};

/// `tasks.create`.
pub fn task(call: &Call, file: &Path) -> Option<ExitCode> {
    let json = call.json;
    let deps = call.values.value("deps").map(comma_list);
    let text = crate::schema::js_trim(call.one("spec")?);
    if text.is_empty() {
        return Some(usage_error(json, "say what the task is"));
    }
    if text.encode_utf16().count() > 4_000 {
        return Some(usage_error(json, "a task spec is at most 4000 characters"));
    }
    let graph = call.values.value("graph").unwrap_or("default");
    if !graph_name(graph) {
        let message = format!("graph {graph}: use letters, digits, dots, dashes, underscores");
        return Some(usage_error(json, &message));
    }
    if crate::profile::window_id().is_some() {
        return None;
    }
    if let Some(coordinator) = call.values.value("coordinator") {
        if crate::lookups::has_records(call)? {
            return None;
        }
        let message = format!("no session {coordinator}; see mesa sessions");
        return Some(fail(json, "not_found", &message));
    }
    let mut wanted: Vec<String> = Vec::new();
    for dep in deps.unwrap_or_default() {
        if !wanted.contains(&dep) {
            wanted.push(dep);
        }
    }
    let id = format!("t-{}", short_id()?);
    let at = now_iso();
    let made = change_json::<Value, String>(file, |current| {
        let Some((tasks, gates)) = valid(current).filter(|(t, _)| settled(t)) else {
            return Change::Original;
        };
        let mut tasks = with_states(tasks);
        let state_of = |dep: &str| {
            tasks
                .iter()
                .find(|t| t["id"] == dep)
                .map(|t| t["state"].clone())
        };
        let unknown: Vec<&str> = wanted
            .iter()
            .map(String::as_str)
            .filter(|d| state_of(d).is_none())
            .collect();
        if !unknown.is_empty() {
            return Change::Fail(format!("no task {}; see mesa tasks", unknown.join(", ")));
        }
        let ready = wanted
            .iter()
            .all(|d| state_of(d).is_some_and(|s| s == "succeeded"));
        let made = json!({
            "id": id,
            "spec": text,
            "graph": graph,
            "deps": wanted,
            "state": if ready { "ready" } else { "pending" },
            "createdAt": at,
        });
        tasks.push(made.clone());
        Change::Next(json!({"tasks": tasks, "gates": gates}), made)
    })?;
    Some(match made {
        Ok(made) => {
            let text = format!("{} {}", made["id"].as_str()?, made["state"].as_str()?);
            say_data(json, &made, &text)
        }
        Err(message) => fail(json, "not_found", &message),
    })
}

/// `gates.create`, once checks.rs found the question and options sound.
pub fn gate(call: &Call, file: &Path) -> Option<ExitCode> {
    let json = call.json;
    let task = call.values.value("task")?;
    let question = crate::schema::js_trim(call.one("question")?);
    let options = comma_list(call.values.value("options")?);
    if crate::profile::window_id().is_some() {
        return None;
    }
    let id = format!("g-{}", short_id()?);
    let at = now_iso();
    let made = change_json::<Value, (&str, String)>(file, |current| {
        let Some((tasks, mut gates)) = valid(current).filter(|(t, _)| settled(t)) else {
            return Change::Original;
        };
        let tasks = with_states(tasks);
        let Some(found) = tasks.iter().find(|t| t["id"] == task) else {
            return Change::Fail(("not_found", format!("no task {task}; see mesa tasks")));
        };
        if !is_live(found) {
            let state = found["state"].as_str().unwrap_or_default();
            let message = format!("task {task} is {state}; a gate needs a live task");
            return Change::Fail(("usage", message));
        }
        let made =
            json!({"id": id, "task": task, "question": question, "options": options, "at": at});
        gates.push(made.clone());
        Change::Next(json!({"tasks": tasks, "gates": gates}), made)
    })?;
    Some(match made {
        Ok(made) => say_data(json, &made, &format!("{id} open on {task}")),
        Err(("usage", message)) => usage_error(json, &message),
        Err((code, message)) => fail(json, code, &message),
    })
}

/// No task running: settle() then only works out the waiting tasks' states (withStates).
fn settled(tasks: &[Value]) -> bool {
    !tasks.iter().any(|t| t["state"] == "running")
}

/// `commaList`: the trimmed, non-empty parts.
fn comma_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(crate::schema::js_trim)
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `shortId(newId)`: a random UUID's last 8 characters.
fn short_id() -> Option<String> {
    let id = crate::state::uuid()?;
    Some(id[id.len() - 8..].to_owned())
}

/// `/^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/`.
fn graph_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && name.len() <= 64
        && chars.all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

#[cfg(test)]
mod tests {
    use super::{comma_list, graph_name};

    #[test]
    fn graph_names_and_lists() {
        assert!(graph_name("tides") && graph_name("a.b_c-1") && graph_name(&"a".repeat(64)));
        assert!(
            !graph_name("")
                && !graph_name("-a")
                && !graph_name("a b")
                && !graph_name(&"a".repeat(65))
        );
        assert_eq!(comma_list(" a, ,b ,"), ["a", "b"]);
    }
}
