//! The parts of a step Chat can inspect. Keep each call even when several share a diff.
use serde_json::{Value, json};

use crate::agents::reading::turns::{Step, StepKind, keep};
use crate::shared::formats::schema::iso_ms;

fn plan(input: &str) -> Option<Value> {
    let input: Value = serde_json::from_str(input).ok()?;
    let tasks = input
        .get("todos")
        .or(input.get("plan"))
        .or(input.get("entries"))?
        .as_array()?;
    let tasks: Vec<Value> = tasks
        .iter()
        .filter_map(|task| {
            let text = task.get("content").or(task.get("step"))?.as_str()?.trim();
            let status = match task["status"].as_str()? {
                "completed" => "completed",
                "in_progress" | "inProgress" => "in_progress",
                "pending" => "pending",
                _ => return None,
            };
            (!text.is_empty()).then(|| json!({"text":text,"status":status}))
        })
        .collect();
    Some(json!(tasks))
}

/// What a command is for, in the agent's own words (Claude's Bash says).
fn purpose(input: &str) -> Option<String> {
    let input: Value = serde_json::from_str(input).ok()?;
    let text = input["description"].as_str()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

pub(super) fn inspect(step: &Step, line: &mut Value) {
    let detail = &step.inspect;
    if let Some(input) = &detail.input {
        line["input"] = json!(input);
    }
    if let Some(output) = &detail.result {
        line["output"] = json!(output);
    }
    if let Some(start) = step.at.as_deref().and_then(iso_ms) {
        line["startedAt"] = json!(step.at);
        let last = detail.output_at.as_deref().and_then(iso_ms);
        if step.status == "running" && !matches!(step.kind, StepKind::Thought { .. }) {
            line["elapsedAt"] = json!(start + 10_000);
            line["quietAt"] = json!(last.unwrap_or(start) + 120_000);
        } else if let Some(end) = last.filter(|end| *end >= start) {
            line["elapsedMs"] = json!(end - start);
            if end - start >= 10_000 {
                line["showElapsed"] = json!(true);
            }
        }
    }
    if let Some(file) = &detail.file {
        line["file"] = json!(file);
    }
    match &step.kind {
        StepKind::Thought { text } => {
            line["kind"] = json!("thought");
            line["thinking"] = json!(text);
        }
        StepKind::Edit {
            path,
            added,
            removed,
            hunk,
        } => {
            line["kind"] = json!("edit");
            line["name"] = json!(detail.edit_name.as_deref().unwrap_or("Edit"));
            line["target"] = json!(path);
            line["added"] = json!(added);
            line["removed"] = json!(removed);
            let patch = keep(&hunk.join("\n")).unwrap_or_default();
            line["hunk"] = patch.lines().map(Value::from).collect();
        }
        StepKind::Tool {
            kind,
            name,
            target,
            output,
        } => {
            line["kind"] = json!(kind);
            line["name"] = json!(name);
            line["target"] = json!(keep(target));
            if *kind == "command"
                && let Some(purpose) = detail.input.as_deref().and_then(purpose)
            {
                line["purpose"] = json!(purpose);
            }
            if !output.is_empty() {
                line["output"] = json!(output);
            }
            if *kind == "plan"
                && step.status != "failed"
                && let Some(tasks) = detail.input.as_deref().and_then(plan)
            {
                line["plan"] = tasks;
            }
            if *kind == "answer"
                || matches!(
                    name.as_str(),
                    "AskUserQuestion" | "ask_question" | "request_user_input" | "ExitPlanMode"
                )
            {
                line["visible"] = json!(true);
            }
        }
    }
    if matches!(step.kind, StepKind::Thought { .. } | StepKind::Edit { .. }) {
        line["visible"] = json!(true);
    }
}

pub(super) fn group(lines: &mut [Value], live: bool) {
    // A finished thought folds with the work it led to; one on its own is all its run has.
    if lines.iter().any(|line| line["kind"] != "thought") {
        for line in lines.iter_mut() {
            if line["kind"] == "thought" && line["status"] != "running" {
                line.as_object_mut()
                    .map(|line| line.shift_remove("visible"));
            }
        }
    }
    let mut edit = None;
    for line in lines.iter_mut() {
        if line["kind"] == "edit" && line["status"] == "done" {
            let (path, first) =
                edit.get_or_insert_with(|| (line["target"].clone(), line["id"].clone()));
            if *path != line["target"] {
                *path = line["target"].clone();
                *first = line["id"].clone();
            }
            line["editGroup"] = first.clone();
        } else {
            edit = None;
        }
    }
    if live {
        show_newest(lines.iter_mut());
    }
}

/// The newest five calls of a turn that goes on show without opening their run.
pub(crate) fn show_newest<'a>(lines: impl DoubleEndedIterator<Item = &'a mut Value>) {
    for line in lines
        .rev()
        .filter(|s| {
            !matches!(s["kind"].as_str(), Some("thought" | "answer"))
                && (s.get("editGroup").is_none() || s["editGroup"] == s["id"])
        })
        .take(5)
    {
        line["visible"] = json!(true);
    }
}
