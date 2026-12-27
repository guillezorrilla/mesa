//! Acceptance criteria live on the task. A worker's outcome and the checks on its checkout
//! answer different questions, so only the latter change when the checkout moves.

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::{
    Bool, Enum, Items, PosInt, S, def, filled, obj, opt, parse, text,
};
use crate::tasks::{activity, commands, file};

fn rows(stored: bool) -> S {
    let mut fields = vec![
        ("text", filled(500)),
        ("required", def(Bool, json!(false))),
        ("kind", def(Enum(&["test", "review"]), json!("test"))),
    ];
    if stored {
        fields.push(("status", Enum(&["unchecked", "passed", "failed", "stale"])));
        fields.push(("evidence", opt(result(true))));
    }
    Items(Box::new(obj(fields)), 1, 50)
}

pub(super) fn schema() -> S {
    rows(true)
}

fn result(stored: bool) -> S {
    let mut fields = vec![
        ("result", Enum(&["passed", "failed"])),
        ("revision", filled(64)),
        ("source", filled(4096)),
        ("assertion", filled(1000)),
    ];
    if stored {
        fields.extend([("by", text()), ("digest", text())]);
    } else {
        fields.push(("criterion", PosInt));
    }
    obj(fields)
}

fn input(raw: &str, schema: S, message: &str) -> Result<Vec<Value>, Failure> {
    let value = serde_json::from_str(raw).ok();
    match parse(&schema, value.as_ref()).flatten() {
        Some(Value::Array(rows)) => Ok(rows),
        _ => Err(Failure::new("usage", message)),
    }
}

pub(super) fn create(raw: &str) -> Result<Value, Failure> {
    let mut rows = input(
        raw,
        rows(false),
        "pass --criteria a JSON array of {text, required?, kind?} (test or review)",
    )?;
    for row in &mut rows {
        row["status"] = json!("unchecked");
    }
    Ok(Value::Array(rows))
}

pub(super) fn goal(task: &Value) -> String {
    let mut goal = task["spec"].as_str().unwrap_or_default().to_owned();
    if let Some(rows) = task["criteria"].as_array() {
        goal.push_str(
            "\n\nAcceptance criteria (mesa report done --evidence, see mesa help --agent report):",
        );
        for (i, row) in rows.iter().enumerate() {
            let required = if row["required"] == true {
                "required"
            } else {
                "optional"
            };
            goal.push_str(&format!(
                "\n{}. {} ({required} {})",
                i + 1,
                row["text"].as_str().unwrap_or_default(),
                row["kind"].as_str().unwrap_or_default()
            ));
        }
    }
    goal
}

pub(super) fn releases(task: &Value) -> bool {
    task["state"] == "succeeded"
        && task["criteria"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|row| row["required"] != true || row["status"] == "passed")
}

// One Git snapshot for both HEAD and changes, including untracked files.
fn revision(sessions: &Path, task: &Value) -> Option<String> {
    let record = crate::sessions::record::store::get(sessions, task["worker"].as_str()?)?;
    let path = record.get("worktree")?["path"].as_str()?;
    if !Path::new(path).join(".git").exists() {
        return None;
    }
    let status = crate::git::command::git(
        path,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ],
    )?
    .ok()?;
    let mut lines = status.lines();
    let head = lines.next()?.strip_prefix("# branch.oid ")?;
    (matches!(head.len(), 40 | 64) && lines.all(|line| line.starts_with("# ")))
        .then(|| head.to_owned())
}

fn digest(path: &str) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > 8 * 1024 * 1024 {
        return None;
    }
    Some(crate::shared::hash::sha256(&std::fs::read(path).ok()?))
}

pub(super) fn refresh(task: &mut Value, sessions: &Path) {
    let Some(rows) = task["criteria"].as_array() else {
        return;
    };
    let current = rows
        .iter()
        .any(|r| r.get("evidence").is_some())
        .then(|| revision(sessions, task))
        .flatten();
    for row in task["criteria"].as_array_mut().into_iter().flatten() {
        let e = &row["evidence"];
        row["status"] = if e.is_null() {
            json!("unchecked")
        } else if current.as_deref() != e["revision"].as_str()
            || e["source"].as_str().and_then(digest).as_deref() != e["digest"].as_str()
        {
            json!("stale")
        } else {
            e["result"].clone()
        };
    }
}

/// Reports attach to the reporting worker's own task. A later check or independent review
/// can replace individual results without sending the parent another completion report.
pub(crate) fn attach(call: &Call, id: &str, raw: &str) -> Result<Value, Failure> {
    let results = input(
        raw,
        Items(Box::new(result(false)), 1, 50),
        "supply a JSON array of {criterion, result, revision, source, assertion}",
    )?;
    let file = crate::profile::context::path_of(call, "tasks");
    let sessions = crate::profile::context::path_of(call, "sessions");
    let caller = crate::receipts::record_scope::caller_found(call)?;
    let by = activity::actor();
    if crate::profile::context::window_id().is_some() && caller.is_none() {
        return Err(Failure::new("usage", "unknown session"));
    }
    commands::change(call, Path::new(&file), |mut tasks, gates| {
        let task = tasks
            .iter_mut()
            .find(|t| t["id"] == id)
            .ok_or_else(|| Failure::new("not_found", format!("no task {id}")))?;
        if !matches!(task["state"].as_str(), Some("running" | "succeeded"))
            || (call.name == "report" && task["worker"] != by)
        {
            return Err(Failure::new(
                "usage",
                "evidence needs the task's current worker",
            ));
        }
        let head = revision(Path::new(&sessions), task)
            .ok_or_else(|| Failure::new("usage", "evidence needs the worker's clean checkout"))?;
        let reviewer = caller.as_ref().and_then(|c| c.get("review"));
        let participant = caller.is_none() || task["worker"] == by || task["coordinator"] == by;
        let mut seen = std::collections::HashSet::new();
        for mut evidence in results {
            let n = evidence["criterion"].as_u64().unwrap_or_default() as usize;
            let row = task["criteria"]
                .get(n.saturating_sub(1))
                .filter(|_| n > 0 && seen.insert(n))
                .ok_or_else(|| {
                    Failure::new("usage", format!("unknown or duplicate criterion {n}"))
                })?;
            let review = row["kind"] == "review";
            if review && (task["worker"] == by || reviewer.is_some_and(|r| r["head"] != head)) {
                return Err(Failure::new(
                    "usage",
                    "review needs an independent reviewer of this revision",
                ));
            }
            if !(participant || review && reviewer.is_some()) {
                return Err(Failure::new(
                    "usage",
                    "only the worker, coordinator or reviewer can add evidence",
                ));
            }
            if evidence["revision"] != head {
                return Err(Failure::new(
                    "usage",
                    format!("criterion {n} needs evidence for {head}"),
                ));
            }
            let path =
                crate::shared::state::absolute(evidence["source"].as_str().unwrap_or_default())?;
            let hash = digest(&path).ok_or_else(|| {
                Failure::new(
                    "usage",
                    format!("criterion {n} needs a readable, nonempty file up to 8 MiB"),
                )
            })?;
            if let Some(fields) = evidence.as_object_mut() {
                fields.shift_remove("criterion");
            }
            evidence["source"] = json!(path);
            evidence["by"] = json!(by);
            evidence["digest"] = json!(hash);
            let row = &mut task["criteria"][n - 1];
            row["status"] = evidence["result"].clone();
            row["evidence"] = evidence;
        }
        let shown = file::with_gates(std::slice::from_ref(task), &gates).remove(0);
        Ok((file::with_states(tasks), gates, shown))
    })
}
