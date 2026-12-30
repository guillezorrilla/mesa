//! Acceptance criteria live on the task. A worker's outcome and the checks on its checkout
//! answer different questions, so only the latter change when the checkout moves.

use super::verification::Snapshot;
use std::collections::HashSet;
use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::{
    Bool, Enum, Items, PosInt, S, Time, def, filled, obj, opt, parse, text,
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
        ("criterion", PosInt),
        ("result", Enum(&["passed", "failed"])),
        ("revision", filled(64)),
        (
            "source",
            S::Text {
                trim: false,
                min: 1,
                max: 4096,
            },
        ),
        ("assertion", filled(1000)),
    ];
    if stored {
        fields.extend([("by", text()), ("digest", text()), ("at", Time)]);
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

pub(crate) fn goal(task: &Value) -> String {
    let mut goal = task["spec"].as_str().unwrap_or_default().to_owned();
    if task.get("criteria").is_some() && crate::sessions::start::open::can_brief(&goal) {
        let id = task["id"].as_str().unwrap_or_default();
        goal.push_str(&format!("\n\nRead the acceptance criteria with mesa tasks show {id} --json. Attach checks with mesa report done --evidence (mesa help --agent report)."));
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

pub(crate) fn report_schema() -> S {
    Items(Box::new(result(true)), 1, 50)
}

/// Validate before an advisor can hold the report. Only a kept report can settle a task.
pub(crate) fn prepare(call: &Call, id: Option<&str>, raw: &str) -> Result<Value, Failure> {
    let mut results = input(
        raw,
        Items(Box::new(result(false)), 1, 50),
        "supply a JSON array of {criterion, result, revision, source, assertion}",
    )?;
    let path = crate::profile::context::path_of(call, "tasks");
    let (tasks, _) = commands::peek(Path::new(&path))?;
    let by = activity::actor();
    // A queued follow-up replaces the session's task pointer before this turn reports.
    let task = match id {
        Some(id) => tasks
            .iter()
            .find(|t| t["id"] == id)
            .ok_or_else(|| Failure::new("not_found", format!("no task {id}")))?,
        None => tasks
            .iter()
            .find(|t| t["worker"] == by && t["state"] == "running" && t.get("criteria").is_some())
            .ok_or_else(|| Failure::usage("evidence needs a running task with criteria"))?,
    };
    let caller = crate::receipts::record_scope::caller_found(call)?;
    if crate::profile::context::window_id().is_some() && caller.is_none() {
        return Err(Failure::usage("unknown session"));
    }
    if !matches!(task["state"].as_str(), Some("running" | "succeeded")) {
        return Err(Failure::usage("evidence needs the task's current worker"));
    }
    let mut snapshot = Snapshot::new(call);
    let head = snapshot
        .head(task)
        .ok_or_else(|| Failure::usage("evidence needs the worker's clean checkout"))?;
    let reviewer = caller.as_ref().and_then(|c| c.get("review"));
    let coordinates = match caller.as_ref().and_then(|c| c["id"].as_str()) {
        Some(id) => crate::sessions::board::successors::Coordinates::of(call, id)?.task(task),
        None => false,
    };
    let participant = caller.is_none() || task["worker"] == by || coordinates;
    let folders = caller
        .as_ref()
        .map(|session| {
            crate::receipts::record_scope::own_folders(call, session)
                .and_then(Result::ok)
                .ok_or_else(|| Failure::usage("cannot determine the session's evidence folders"))
        })
        .transpose()?;
    let mut seen = HashSet::new();
    let at = crate::shared::state::now_iso();
    for evidence in &mut results {
        let n = number(evidence);
        let row = task["criteria"]
            .get(n.saturating_sub(1))
            .filter(|_| n > 0 && seen.insert(n))
            .ok_or_else(|| Failure::usage(format!("unknown or duplicate criterion {n}")))?;
        let assertion = crate::sessions::window::terminal_text::plain_text(
            evidence["assertion"].as_str().unwrap_or_default(),
        );
        if !crate::shared::text::untrusted::has_visible_text(&assertion) {
            return Err(Failure::usage(format!(
                "criterion {n} needs a visible assertion"
            )));
        }
        let review = row["kind"] == "review";
        if review && (task["worker"] == by || reviewer.is_some_and(|r| r["head"] != head)) {
            return Err(Failure::usage(
                "review needs an independent reviewer of this revision",
            ));
        }
        if !(participant || review && reviewer.is_some()) {
            return Err(Failure::usage(
                "only the worker, coordinator or reviewer can add evidence",
            ));
        }
        if evidence["revision"] != head {
            return Err(Failure::usage(format!(
                "criterion {n} needs evidence for {head}"
            )));
        }
        let source = evidence["source"].as_str().unwrap_or_default();
        let path = std::fs::canonicalize(source)
            .ok()
            .and_then(|p| p.into_os_string().into_string().ok())
            .filter(|p| p.encode_utf16().count() <= 4096)
            .ok_or_else(|| {
                Failure::usage(format!("criterion {n} needs an existing evidence file"))
            })?;
        if let Some(roots) = &folders
            && !roots
                .iter()
                .any(|root| crate::skills::service::inside(&path, root) == Some(true))
        {
            return Err(Failure::usage(
                "a session reads evidence only from its own folders",
            ));
        }
        let hash = snapshot.digest(&path).ok_or_else(|| {
            Failure::usage(format!(
                "criterion {n} needs a readable, nonempty file up to 8 MiB"
            ))
        })?;
        evidence["assertion"] = json!(assertion);
        evidence["source"] = json!(path);
        evidence["at"] = json!(at);
        evidence["by"] = json!(by);
        evidence["digest"] = json!(hash);
    }
    Ok(json!({"task":task["id"], "worker":task["worker"], "evidence":results}))
}

/// Settle a queued turn's evidence before a later report can replace it in the ledger.
/// Recheck the incoming assignment here too, in case another report already settled it.
pub(crate) fn before_replacing(
    call: &Call,
    previous: &Value,
    report: &Value,
) -> Result<(), Failure> {
    if previous.get("evidence").is_none()
        && previous.get("heldTask").is_none()
        && report.get("evidence").is_none()
    {
        return Ok(());
    }
    let path = crate::profile::context::path_of(call, "tasks");
    commands::change(call, Path::new(&path), |tasks, gates| {
        if report.get("evidence").is_some()
            && !tasks.iter().any(|t| {
                t["id"] == report["task"]
                    && t["state"] == "running"
                    && t["worker"] == report["child"]
            })
        {
            return Err(Failure::usage(
                "task already settled or reassigned; use mesa tasks evidence for later checks",
            ));
        }
        Ok((tasks, gates, ()))
    })
}

fn number(evidence: &Value) -> usize {
    evidence["criterion"].as_u64().unwrap_or_default() as usize
}

pub(super) fn apply(task: &mut Value, report: &Value) {
    if task["id"] != report["task"] {
        return;
    }
    for e in report["evidence"].as_array().into_iter().flatten() {
        if let Some(n) = number(e).checked_sub(1)
            && let Some(row) = task.get_mut("criteria").and_then(|rows| rows.get_mut(n))
        {
            // Advisor sign-off changes the report time, not when the check was submitted.
            let previous = &row["evidence"];
            if previous["at"].as_str() > e["at"].as_str()
                || (previous["at"] == e["at"] && previous["result"] == "failed")
            {
                continue;
            }
            row["status"] = e["result"].clone();
            row["evidence"] = e.clone();
        }
    }
}

pub(super) fn attach(call: &Call, id: &str, raw: &str) -> Result<Value, Failure> {
    let results = prepare(call, Some(id), raw)?;
    let file = crate::profile::context::path_of(call, "tasks");
    commands::change(call, Path::new(&file), |mut tasks, gates| {
        let task = tasks
            .iter_mut()
            .find(|t| {
                t["id"] == id
                    && t["worker"] == results["worker"]
                    && matches!(t["state"].as_str(), Some("running" | "succeeded"))
            })
            .ok_or_else(|| Failure::usage("the worker changed, check the task again"))?;
        apply(task, &results);
        Ok((file::with_states(tasks), gates, ()))
    })?;
    Ok(results)
}
