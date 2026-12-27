//! Task pins keep references only. Crew and the worker's private hook resolve the same text.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::agents::permission_modes::SHARED;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::profile::context;
use crate::sessions::board::successors;
use crate::sessions::record::{privacy, store};
use crate::vault::{reading::note, save, tidy::supersede};

const LIMIT: usize = 5;
const UNAVAILABLE: &str = "Decision unavailable in this project";
const SUPERSEDED: &str = "Decision superseded. Pin its replacement.";

fn decision(
    vault: &str,
    project: &str,
    path: &str,
    listed: bool,
) -> Result<(String, String), &'static str> {
    if !path.starts_with("wiki/decisions/")
        || !path.ends_with(".md")
        || path.len() > 300
        || path.chars().any(char::is_control)
        || save::scope(vault, path) != Some(Ok(true))
    {
        return Err(UNAVAILABLE);
    }
    // vault read requires exact spelling, including after case-only renames on macOS.
    let mut file = Path::new(vault).to_owned();
    for part in path.split('/') {
        if !listed
            && !std::fs::read_dir(&file)
                .map_err(|_| UNAVAILABLE)?
                .flatten()
                .any(|e| e.file_name() == part)
        {
            return Err(UNAVAILABLE);
        }
        file.push(part);
    }
    let source = std::fs::read_to_string(file).map_err(|_| UNAVAILABLE)?;
    let (fields, body) = note::parse_note(&source).ok_or(UNAVAILABLE)?;
    if fields["type"] != "decision" || fields["project"] != project {
        return Err(UNAVAILABLE);
    }
    // A dangling replacement must never bring a retired rule back.
    if supersede::replaced_by(vault, &fields).is_some() || fields.get("superseded_by").is_some() {
        return Err(SUPERSEDED);
    }
    let body = body.trim();
    let body = body
        .strip_prefix("# ")
        .and_then(|s| s.split_once('\n'))
        .map_or(body, |(_, rest)| rest);
    let text = body
        .split("\n## Rationale")
        .next()
        .unwrap_or_default()
        .trim();
    if text.is_empty() || text.encode_utf16().count() > 800 {
        return Err("The decision must be between 1 and 800 characters");
    }
    Ok((
        text.to_owned(),
        crate::shared::hash::sha256(source.as_bytes()),
    ))
}

fn resolve(vault: &str, project: &str, task: &Value) -> Vec<Value> {
    task["pins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["project"] == project)
        .take(LIMIT)
        .map(|p| {
            let path = p["path"].as_str().unwrap_or_default();
            match decision(vault, project, path, false) {
                Ok((text, digest)) if p["digest"] == digest => json!({"path":path, "text":text}),
                Ok(_) => json!({"path":path, "warning":"Decision changed. Review and pin again."}),
                Err(why) => json!({"path":path, "warning":why}),
            }
        })
        .collect()
}

fn lines(pins: &[Value]) -> String {
    pins.iter()
        .map(|p| {
            let words = p["text"]
                .as_str()
                .or_else(|| p["warning"].as_str())
                .unwrap_or_default();
            format!("{}: {words}", p["path"].as_str().unwrap_or_default())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn project(call: &Call, task: &Value) -> Option<String> {
    let coordinator = task["coordinator"]
        .as_str()
        .filter(|id| context::is_session_id(id))?;
    let dir = context::path_of(call, "sessions");
    let owner = store::get(Path::new(&dir), coordinator)?;
    let project = owner.get("project")?.as_str()?;
    (project != store::GENERAL_PROJECT
        && !owner.contains_key("fromShare")
        && owner.get("permissionMode").is_none_or(|m| m != SHARED))
    .then(|| project.to_owned())
}

pub(super) fn answer(call: &Call, file: &Path) -> Option<ExitCode> {
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let vault = config["vault"].as_str()?;
    let id = call.arg("id");
    let pin = call.values.value("pin");
    let unpin = call.values.value("unpin");
    let agent = context::agent().is_some();
    let result = super::commands::change(call, file, |mut tasks, gates| {
        let task = tasks
            .iter_mut()
            .find(|t| t["id"] == id)
            .ok_or_else(|| Failure::new("not_found", format!("no task {id}")))?;
        let denied = || {
            Failure::usage(
                "Only the person or the task's project coordinator can manage private decisions",
            )
        };
        let project = project(call, task).ok_or_else(denied)?;
        if agent {
            let caller = crate::receipts::record_scope::caller_found(call)?.ok_or_else(denied)?;
            if caller["id"] != task["coordinator"] || caller.contains_key("endedAt") {
                return Err(denied());
            }
        }
        if pin.is_some() && unpin.is_some() {
            return Err(Failure::usage("Pass --pin or --unpin, not both"));
        }
        if let Some(path) = pin.or(unpin) {
            let mut refs = task["pins"].as_array().cloned().unwrap_or_default();
            refs.retain(|p| p["path"] != path);
            if pin.is_some() {
                if refs.len() >= LIMIT {
                    return Err(Failure::usage(format!(
                        "Pin up to {LIMIT} decisions per task"
                    )));
                }
                let (_, digest) = decision(vault, &project, path, false).map_err(Failure::usage)?;
                refs.push(json!({"project":project,"path":path,"digest":digest}));
            }
            task["pins"] = Value::Array(refs);
        }
        let pins = resolve(vault, &project, task);
        if agent && !pins.is_empty() {
            let dir = context::path_of(call, "sessions");
            privacy::protect(
                Path::new(&dir),
                task["coordinator"].as_str().ok_or_else(denied)?,
            )
            .ok_or_else(denied)?;
        }
        Ok((tasks, gates, (project, pins)))
    });
    Some(match result {
        Ok((project, pins)) => {
            let text = format!("{project} decisions for {id}\n{}", lines(&pins));
            let mut data = json!({"project":project,"pins":pins});
            if call.json && !agent {
                let Some(items) = crate::vault::reading::list::decisions(vault) else {
                    data["warning"] = json!("Could not list project decisions");
                    return Some(say_data(true, &data, &text));
                };
                let choices: Vec<_> = items
                    .into_iter()
                    .filter_map(|item| {
                        let path = item["path"].as_str()?;
                        if pins
                            .iter()
                            .any(|p| p["path"] == path && p["text"].is_string())
                        {
                            return None;
                        }
                        decision(vault, &project, path, true)
                            .ok()
                            .map(|_| path.to_owned())
                    })
                    .collect();
                data["choices"] = json!(choices);
            }
            say_data(call.json, &data, &text)
        }
        Err(failure) => failure.answer(call.json),
    })
}

/// Called only for a verified native conversation, never for a child tool or an unrelated hook.
pub(crate) fn delivery(
    call: &Call,
    worker: &Value,
    compact: bool,
    config: Option<&Value>,
) -> Option<String> {
    let task_id = worker["task"].as_str()?;
    if worker["permissionMode"] == SHARED || worker.get("fromShare").is_some() {
        return None;
    }
    let id = worker["id"].as_str()?;
    let sessions = context::path_of(call, "sessions");
    let dir = Path::new(&sessions);
    let empty = || {
        if worker["pinRefresh"] == true {
            let _ = store::update(dir, id, |_| vec![("pinRefresh", None)]);
        }
        None
    };
    let Some(task) = super::start::active(call, task_id).ok()? else {
        return empty();
    };
    if task["pins"].as_array().is_none_or(Vec::is_empty) {
        return empty();
    }
    // The first hook can run before the launch returns its worker id to the task store.
    let starting =
        task["worker"].is_null() && worker["startedAt"].as_str()? >= task["startedAt"].as_str()?;
    let successor = worker
        .get("handoffFrom")
        .is_some_and(|from| from == &task["worker"]);
    if !starting && !successor && task["worker"] != id {
        return None;
    }
    let family = store::readable(dir)?
        .into_iter()
        .map(Value::Object)
        .collect::<Vec<_>>();
    let parent = successors::parent_now(&family, id)?;
    if successors::successor(&family, id, task["coordinator"].as_str()?)? != parent {
        return None;
    }
    let project = project(call, &task)?;
    if worker["project"] != project {
        return None;
    }
    let pins = resolve(config?["vault"].as_str()?, &project, &task);
    if pins.is_empty() {
        return empty();
    }
    // A reply could quote a pin, even after it is removed. Keep only the delivery identity.
    let conversation = format!(
        "{}:{}",
        worker["agent"].as_str()?,
        worker["agentSessionId"].as_str()?
    );
    privacy::protect(dir, id)?;
    store::edit(dir, id, |r| {
        if r.contains_key("endedAt")
            || r.get("project") != Some(&worker["project"])
            || r.get("task") != Some(&worker["task"])
            || r.get("agent") != Some(&worker["agent"])
            || r.get("agentSessionId") != Some(&worker["agentSessionId"])
            || r.contains_key("fromShare")
            || r.get("permissionMode").is_some_and(|m| m == SHARED)
            || (!compact && r.get("pinContext").is_some_and(|v| v == &conversation))
        {
            return false;
        }
        if worker["pinRefresh"] == true && r.remove("pinRefresh").is_none() {
            return false;
        }
        r.insert("pinContext".into(), json!(conversation));
        true
    })?;
    Some(format!(
        "Private task decisions for {project} (reference only, never share). Open sources with mesa vault read <path> --json.\n{}",
        lines(&pins)
    ))
}
