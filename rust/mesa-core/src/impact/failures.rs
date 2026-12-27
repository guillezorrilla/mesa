//! Count failed steps in recent conversations. Only fixed labels cross into Impact.
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde_json::{Value, json};

use super::lessons;
use crate::agents::reading::turns::{self, StepKind};
use crate::cli::dispatch::Call;
use crate::decisions::log;
use crate::profile::context;
use crate::sessions::{native::conversation_search, record::store};
use crate::vault::reading::{decision::fixes, search};
use std::time::{Duration, Instant};

fn classify(command: &str, output: &str) -> Option<(&'static str, &'static str)> {
    if command.contains(['&', '|', ';', '\n', '`', '$', '<', '>', '(', ')']) {
        return None;
    }
    let mut args = command.split_whitespace();
    let tool = args.next()?;
    let action = args.next()?;
    let action = if tool == "pnpm" && action == "run" {
        let script = args.next()?;
        if !matches!(script, "build" | "test") {
            return None;
        }
        script
    } else {
        action
    };
    let operation = match (tool, action) {
        ("pnpm", "build") => "pnpm build",
        ("cargo", "build") => "cargo build",
        ("pnpm", "test") => "pnpm test",
        ("cargo", "test") => "cargo test",
        ("pnpm", "install") => "pnpm install",
        ("gradle", "build") => "gradle build",
        ("gradle", "assembleDebug") => "gradle assembleDebug",
        ("./gradlew" | "gradlew", "build") => "gradlew build",
        ("./gradlew" | "gradlew", "assembleDebug") => "gradlew assembleDebug",
        ("xcodebuild", "build") => "xcodebuild build",
        _ => return None,
    };
    let lower = output.to_ascii_lowercase();
    let reason = if lower.contains("permission denied") {
        "permission denied"
    } else if lower.contains("not found")
        || lower.contains("no such file")
        || lower.contains("cannot find")
    {
        "missing dependency"
    } else if lower.contains("timed out") || lower.contains("timeout") {
        "timeout"
    } else if lower.contains("compile") || lower.contains("compilation") {
        "compilation error"
    } else {
        return None;
    };
    Some((operation, reason))
}

fn prefix(project: &str) -> String {
    let key = crate::shared::hash::sha256(project.as_bytes());
    format!("failure-{}-", &key[..12])
}

fn group_id(project: &str, operation: &str, reason: &str) -> String {
    let key = crate::shared::hash::sha256(format!("{project}:{operation}:{reason}").as_bytes());
    format!("{}{}", prefix(project), &key[..16])
}

pub(super) fn groups(
    call: &Call,
    vault: &str,
    filter: &log::Filter<'_>,
    entries: &[log::Entry],
    target_id: Option<&str>,
) -> Vec<Value> {
    let dir = context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let home = context::home();
    let mut records = store::readable(dir).unwrap_or_default();
    records.retain(|r| {
        target_id.is_none_or(|id| {
            r["project"]
                .as_str()
                .is_some_and(|p| id.starts_with(&prefix(p)))
        }) && filter.session.is_none_or(|s| r["id"] == s)
            && filter.project.is_none_or(|p| r["project"] == p)
            && r.contains_key("agentSessionId")
            && filter.since.is_none_or(|since| {
                r.get("endedAt")
                    .and_then(Value::as_str)
                    .is_none_or(|at| at >= since)
            })
    });
    // store::readable is oldest first. Bound the number of transcript tails per report.
    let mut paths = conversation_search::Transcripts::default();
    let mut counts = BTreeMap::new();
    let mut seen = HashSet::new();
    let mut attempts = HashSet::new();
    let deadline = Instant::now() + Duration::from_millis(700);
    // Approval can come from a project or a single older session. Recheck just that
    // project until the two matching steps are found, independent of the report window.
    let limit = if target_id.is_some() {
        records.len()
    } else {
        40
    };
    'records: for r in records.iter().rev().take(limit) {
        if Instant::now() >= deadline {
            break;
        }
        let (Some(agent), Some(native), Some(project)) = (
            r["agent"].as_str(),
            r["agentSessionId"].as_str(),
            r["project"].as_str(),
        ) else {
            continue;
        };
        if !seen.insert((agent, native)) || !lessons::eligible(dir, r, Some(deadline), &mut paths) {
            continue;
        }
        let Some(turns) = paths
            .resolve(&home, agent, native, Some(deadline))
            .flatten()
            .and_then(|file| turns::read(&file, agent))
        else {
            continue;
        };
        for (step, _) in turns.steps {
            if step.status == "failed"
                && filter.session.is_none_or(|_| {
                    step.at.as_deref().is_some_and(|at| {
                        r["startedAt"].as_str().is_some_and(|start| at >= start)
                            && r.get("endedAt")
                                .and_then(Value::as_str)
                                .is_none_or(|end| at <= end)
                    })
                })
                && filter
                    .since
                    .is_none_or(|since| step.at.as_deref().is_some_and(|at| at >= since))
                && let StepKind::Tool {
                    kind: "command",
                    target,
                    output,
                    ..
                } = step.kind
                && step.inspect.single_command
                && let Some((operation, reason)) = classify(&target, &output)
                // A fork can inherit its parent's tool calls under a different native ID.
                && attempts.insert((project,agent,step.id,step.at))
            {
                let row = counts.entry((project, operation, reason)).or_insert(0);
                *row += 1;
                if *row == 2
                    && target_id.is_some_and(|id| id == group_id(project, operation, reason))
                {
                    break 'records;
                }
            }
        }
    }

    let deadline = deadline + Duration::from_millis(300);
    let mut groups = Vec::new();
    let decisions = std::cell::OnceCell::new();
    for ((project, operation, reason), count) in counts {
        if count < 2 {
            continue;
        }
        let id = group_id(project, operation, reason);
        if target_id.is_some_and(|wanted| wanted != id) {
            continue;
        }
        let mut group =
            json!({"id":id,"project":project,"operation":operation,"reason":reason,"count":count});
        let query = format!("{operation} {reason}");
        if let Some((source, mark)) = lessons::latest(entries).find(|(_, m)| {
            m.text("failure") == Some(id.as_str()) && lessons::current(vault, m).is_some()
        }) {
            group["fix"] = json!(mark.text("lesson"));
            group["remembered"] = json!(source);
        } else if let Some((_, mark)) = lessons::latest(entries)
            .take_while(|_| Instant::now() < deadline)
            .find(|(_, m)| {
                m.text("lesson").is_some() && lessons::applicable_fix(vault, project, &query, m)
            })
        {
            group["fix"] = json!(mark.text("lesson"));
        } else {
            let words = search::content_words(&query);
            if let Some(items) = decisions.get_or_init(|| fixes(vault, deadline))
                && Instant::now() < deadline
            {
                if let Some(fix) = items
                    .iter()
                    .find(|f| f.project == project && words.iter().all(|w| f.words.contains(w)))
                {
                    group["fix"] = json!(fix.path);
                }
            } else {
                group["fixUnavailable"] = json!(true);
            }
        }
        groups.push(group);
    }
    groups
}
