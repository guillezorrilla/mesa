//! Count failed steps in recent conversations. Only fixed labels cross into Impact.
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde_json::{Value, json};

use super::lessons;
use crate::agents::reading::turns::{self, StepKind};
use crate::cli::dispatch::Call;
use crate::decisions::{context::sources_of, log};
use crate::profile::context;
use crate::sessions::{native::conversation_search, record::store};

fn classify(command: &str, output: &str) -> Option<(&'static str, &'static str)> {
    if command.contains(['&', '|', ';', '\n', '`', '$', '<', '>', '(', ')']) {
        return None;
    }
    let mut args = command.split_whitespace();
    let tool = args.next()?;
    let action = args.next()?;
    let action = if action == "run" {
        args.next()?
    } else {
        action
    };
    let operation = match (tool, action) {
        ("pnpm", "build") => "pnpm build",
        ("cargo", "build") => "cargo build",
        ("pnpm", "test") => "pnpm test",
        ("cargo", "test") => "cargo test",
        ("pnpm", "install") => "pnpm install",
        ("gradle" | "./gradlew", "build" | "assembleDebug") => "gradle build",
        ("xcodebuild", _) => "xcodebuild build",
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
    let mut counts = BTreeMap::new();
    let mut seen = HashSet::new();
    // Approval can come from a project or a single older session. Recheck just that
    // project until the two matching steps are found, independent of the report window.
    let limit = if target_id.is_some() {
        records.len()
    } else {
        40
    };
    'records: for r in records.iter().rev().take(limit) {
        let (Some(agent), Some(native), Some(project)) = (
            r["agent"].as_str(),
            r["agentSessionId"].as_str(),
            r["project"].as_str(),
        ) else {
            continue;
        };
        if !seen.insert((agent, native)) || !lessons::eligible(dir, r, None) {
            continue;
        }
        let Some(turns) = conversation_search::transcript(&home, agent, native)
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
                && let Some((operation, reason)) = classify(&target, &output)
            {
                let row = counts.entry((project, operation, reason)).or_insert((0, r));
                row.0 += 1;
                if row.0 == 2
                    && target_id.is_some_and(|id| id == group_id(project, operation, reason))
                {
                    break 'records;
                }
            }
        }
    }

    let mut groups = Vec::new();
    for ((project, operation, reason), (count, record)) in counts {
        if count < 2 {
            continue;
        }
        let id = group_id(project, operation, reason);
        if target_id.is_some_and(|wanted| wanted != id) {
            continue;
        }
        let mut group =
            json!({"id":id,"project":project,"operation":operation,"reason":reason,"count":count});
        if let Some((source, mark)) = lessons::latest(entries).find(|(_, m)| {
            m.text("failure") == Some(id.as_str()) && lessons::current(vault, m).is_some()
        }) {
            group["fix"] = json!(mark.text("lesson"));
            group["remembered"] = json!(source);
        } else {
            let query = format!("{operation} {reason}");
            let words = crate::vault::reading::search::content_words(&query);
            if let Some(Ok(found)) = sources_of(call, vault, record, &query, true, None)
                && let Some(path) = found
                    .sources
                    .iter()
                    .filter(|s| s.shared.len() == words.len())
                    .filter_map(|s| s.id.strip_prefix("note:"))
                    .find(|path| {
                        crate::vault::reading::decision::decision(vault, project, path, true)
                            .is_ok()
                    })
            {
                group["fix"] = json!(path);
            }
        }
        groups.push(group);
    }
    groups
}
