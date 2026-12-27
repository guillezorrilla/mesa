//! `tasks create` and `gates create` (tasks/tasks.ts, tasks/gates.ts): a new task or decision gate
//! written to the profile's `tasks.json` under its lock, with a fresh short id and the time. The
//! caller's session (a Mesa window) and a named --coordinator are read from the session records.
//! Running tasks are settled first (tasks/file.rs `settled_file`).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data, usage_error};
use crate::shared::state::{Change, change_json, now_iso};
use crate::tasks::file::{is_live, next_file, settled_file, with_states};

/// `tasks.create`.
pub fn task(call: &Call, file: &Path) -> Option<ExitCode> {
    let json = call.json;
    let deps = call.values.value("deps").map(comma_list);
    let from_file = match call.values.value("spec-file") {
        Some(_) if call.one("spec").is_some() => {
            return Some(usage_error(json, "pass a spec or --spec-file, not both"));
        }
        Some(path) => match crate::tasks::spec_file::read(path) {
            Ok(text) => Some(text),
            Err(message) => return Some(usage_error(json, &message)),
        },
        None => None,
    };
    let text = crate::shared::formats::schema::js_trim(
        from_file
            .as_deref()
            .or(call.one("spec"))
            .unwrap_or_default(),
    );
    if text.is_empty() {
        return Some(usage_error(json, "say what the task is"));
    }
    if text.encode_utf16().count() > 4_000 {
        return Some(usage_error(json, "a task spec is at most 4000 characters"));
    }
    let criteria = match call
        .values
        .value("criteria")
        .map(super::criteria::create)
        .transpose()
    {
        Ok(rows) => rows,
        Err(failure) => return Some(failure.answer(json)),
    };
    let graph = call.values.value("graph").unwrap_or("default");
    if !graph_name(graph) {
        let message = format!("graph {graph}: use letters, digits, dots, dashes, underscores");
        return Some(usage_error(json, &message));
    }
    let sessions = crate::profile::context::path_of(call, "sessions");
    let coordinator = match call.values.value("coordinator") {
        Some(coordinator) => {
            match crate::receipts::record_scope::find(Path::new(&sessions), coordinator) {
                Ok(Some(_)) => Some(coordinator.to_owned()),
                Ok(None) => {
                    let message = format!("no session {coordinator}; see mesa sessions");
                    return Some(fail(json, "not_found", &message));
                }
                Err(failure) => return Some(failure.answer(json)),
            }
        }
        None => match caller_id(call) {
            Ok(id) => id,
            Err(code) => return Some(code),
        },
    };
    let mut wanted: Vec<String> = Vec::new();
    for dep in deps.unwrap_or_default() {
        if !wanted.contains(&dep) {
            wanted.push(dep);
        }
    }
    let id = format!("t-{}", short_id());
    let at = now_iso();
    let (_, checked) = super::verification::before_change(call, file);
    let made = change_json::<Value, Failure>(file, |current| {
        let (mut tasks, gates) = match checked(current) {
            Ok(read) => read,
            Err(failure) => return Change::Fail(failure),
        };
        let dependency = |dep: &str| tasks.iter().find(|t| t["id"] == dep);
        let unknown: Vec<&str> = wanted
            .iter()
            .map(String::as_str)
            .filter(|d| dependency(d).is_none())
            .collect();
        if !unknown.is_empty() {
            let message = format!("no task {}; see mesa tasks", unknown.join(", "));
            return Change::Fail(Failure::new("not_found", message));
        }
        let ready = wanted
            .iter()
            .all(|d| dependency(d).is_some_and(super::criteria::releases));
        let mut made = json!({
            "id": id,
            "spec": text,
            "graph": graph,
            "deps": wanted,
            "state": if ready { "ready" } else { "pending" },
        });
        if let Some(rows) = criteria {
            made["criteria"] = rows;
        }
        if let Some(coordinator) = &coordinator {
            made["coordinator"] = json!(coordinator);
        }
        made["createdAt"] = json!(at);
        tasks.push(made.clone());
        Change::Next(next_file(tasks, gates), made)
    })?;
    Some(match made {
        Ok(mut made) => {
            let mut text = format!("{id} {}", made["state"].as_str().unwrap_or_default());
            // The step that follows a ready task: start it, with every other ready one.
            if made["state"] == "ready" {
                let project = coordinator
                    .as_deref()
                    .and_then(|c| crate::sessions::record::store::get(Path::new(&sessions), c))
                    .and_then(|r| r.get("project")?.as_str().map(str::to_owned))
                    .unwrap_or_else(|| "<project>".to_owned());
                let next = format!("mesa worker {project} --ready");
                text.push_str(&format!("\nnext: {next}"));
                made["next"] = json!(next);
            }
            say_data(json, &made, &text)
        }
        Err(failure) => failure.answer(json),
    })
}

/// `gates.create`, once cli/checks.rs found the question and options sound.
pub fn gate(call: &Call, file: &Path) -> Option<ExitCode> {
    let json = call.json;
    // Both flags are required: the prelude has refused a call without them.
    let task = call.values.value("task").unwrap_or_default();
    let question = crate::shared::formats::schema::js_trim(call.arg("question"));
    let options = comma_list(call.values.value("options").unwrap_or_default());
    let by = match caller_id(call) {
        Ok(by) => by,
        Err(code) => return Some(code),
    };
    let id = format!("g-{}", short_id());
    let at = now_iso();
    let made = change_json::<Value, (&str, String)>(file, |current| {
        let (tasks, mut gates) = match settled_file(call, file, current) {
            Ok(read) => read,
            Err(failure) => return Change::Fail((failure.code, failure.message)),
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
        let mut made = json!({"id": id, "task": task, "question": question, "options": options});
        if let Some(option) = call.values.value("recommend") {
            made["recommend"] = json!(crate::shared::formats::schema::js_trim(option));
        }
        if let Some(by) = &by {
            made["by"] = json!(by);
        }
        made["at"] = json!(at);
        gates.push(made.clone());
        Change::Next(next_file(tasks, gates), made)
    })?;
    Some(match made {
        Ok(made) => say_data(json, &made, &format!("{id} open on {task}")),
        Err(("usage", message)) => usage_error(json, &message),
        Err((code, message)) => fail(json, code, &message),
    })
}

/// `commaList`: the trimmed, non-empty parts.
pub(crate) fn comma_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(crate::shared::formats::schema::js_trim)
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `shortId(newId)`: a random UUID's last 8 characters.
pub(crate) fn short_id() -> String {
    // INFALLIBLE: a UUID only needs /dev/urandom.
    let id = crate::shared::state::uuid().expect("a UUID");
    id[id.len() - 8..].to_owned()
}

/// `callerOf(...).session?.id`: the id of the session whose window runs this, or store.find's
/// throw as the answer.
fn caller_id(call: &Call) -> Result<Option<String>, ExitCode> {
    let own = crate::receipts::record_scope::caller_found(call).map_err(|f| f.answer(call.json))?;
    Ok(own.and_then(|r| Some(r.get("id")?.as_str()?.to_owned())))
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
