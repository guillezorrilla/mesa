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

pub(super) fn groups(
    call: &Call,
    vault: &str,
    filter: &log::Filter<'_>,
    entries: &[log::Entry],
) -> Vec<Value> {
    let dir = context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let home = context::home();
    let mut records = store::readable(dir).unwrap_or_default();
    records.retain(|r| {
        filter.session.is_none_or(|s| r["id"] == s)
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
    for r in records.iter().rev().take(40) {
        let (Some(agent), Some(native), Some(project)) = (
            r["agent"].as_str(),
            r["agentSessionId"].as_str(),
            r["project"].as_str(),
        ) else {
            continue;
        };
        if !seen.insert((agent, native)) || !lessons::eligible(dir, r) {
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
            }
        }
    }

    let mut groups = Vec::new();
    for ((project, operation, reason), (count, record)) in counts {
        if count < 2 {
            continue;
        }
        let key = crate::shared::hash::sha256(format!("{project}:{operation}:{reason}").as_bytes());
        let id = format!("failure-{}", &key[..20]);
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
                && let Some(source) = found.sources.iter().find(|s| s.shared.len() == words.len())
            {
                group["fix"] = json!(source.id.strip_prefix("note:"));
            }
        }
        groups.push(group);
    }
    groups
}
