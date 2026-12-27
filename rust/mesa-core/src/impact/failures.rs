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
use crate::shared::formats::schema::iso_offset_ms;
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
    let reason = lower.lines().find_map(|line| {
        let line = line.trim();
        if line.ends_with("... ok") {
            None
        } else if line.contains("permission denied") {
            Some("permission denied")
        } else if line.starts_with("not found")
            || line.contains(" not found")
            || line.contains("no such file")
            || line.contains("cannot find")
        {
            Some("missing dependency")
        } else if line.contains("timed out")
            || line.starts_with("timeout")
            || line.contains("error: timeout")
        {
            Some("timeout")
        } else if [
            "could not compile",
            "compilation failed",
            "compilation error",
            "compile error",
        ]
        .iter()
        .any(|s| line.contains(s))
        {
            Some("compilation error")
        } else {
            None
        }
    })?;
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
    let deadline = Instant::now() + Duration::from_millis(700);
    let since = filter.since.and_then(iso_offset_ms);
    let mut records = match filter.session {
        Some(id) => store::get(dir, id).into_iter().collect(),
        None => store::readable(dir).unwrap_or_default(),
    };
    records.retain(|r| {
        target_id.is_none_or(|id| {
            r["project"]
                .as_str()
                .is_some_and(|p| id.starts_with(&prefix(p)))
        }) && filter.session.is_none_or(|s| r["id"] == s)
            && filter.project.is_none_or(|p| r["project"] == p)
            && r.contains_key("agentSessionId")
            && since.is_none_or(|since| {
                r.get("endedAt")
                    .and_then(Value::as_str)
                    .and_then(iso_offset_ms)
                    .is_none_or(|at| at >= since)
            })
    });
    // store::readable is oldest first. Bound the number of transcript tails per report.
    let mut paths = conversation_search::Transcripts::default();
    let mut counts = BTreeMap::new();
    let mut attempts = HashSet::new();
    // Approval can come from a project or a single older session. Recheck just that
    // project until the two matching steps are found, independent of the report window.
    let limit = if let Some(id) = target_id {
        // Check the selected session before a newer resume or fork with the same calls.
        let source = id.rsplit('-').next().unwrap_or_default();
        records.sort_by_key(|r| r["id"] == source);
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
        if !lessons::eligible(dir, r, Some(deadline), &mut paths) {
            continue;
        }
        let Some(turns) = paths
            .resolve(&home, agent, native, Some(deadline))
            .flatten()
            .and_then(|file| turns::read(&file, agent))
        else {
            continue;
        };
        // Claude copies globally identified calls across nested forks. Other agents use local IDs.
        let conversation = (agent != "claude").then_some(native);
        let Some(start) = r["startedAt"].as_str().and_then(iso_offset_ms) else {
            continue;
        };
        let end = r
            .get("endedAt")
            .and_then(Value::as_str)
            .and_then(iso_offset_ms);
        for (step, _) in turns.steps {
            if step.status == "failed"
                && let Some(at) = step.at.as_deref().and_then(iso_offset_ms)
                && at >= start
                && end.is_none_or(|end| at <= end)
                && since.is_none_or(|since| at >= since)
                && let StepKind::Tool {
                    kind: "command",
                    target,
                    output,
                    ..
                } = step.kind
                && step.inspect.single_command
                && let Some((operation, reason)) = classify(&target, &output)
                && attempts.insert((project, agent, conversation, step.id, at))
            {
                // Count by failure, but keep independent approvals for different source sessions.
                let (count, source) = counts.entry((project, operation, reason)).or_insert((0, r));
                *count += 1;
                if *count == 2
                    && let Some(id) = target_id
                    && let Some((key, session)) = id.rsplit_once('-')
                    && source["id"] == session
                    && key == group_id(project, operation, reason)
                {
                    break 'records;
                }
            }
        }
    }

    let deadline = deadline + Duration::from_millis(300);
    let mut groups = Vec::new();
    let decisions = std::cell::OnceCell::new();
    for ((project, operation, reason), (count, source)) in counts {
        if count < 2 {
            continue;
        }
        let key = format!("{}-", group_id(project, operation, reason));
        let id = format!("{key}{}", source["id"].as_str().unwrap_or_default());
        if target_id.is_some_and(|wanted| wanted != id) {
            continue;
        }
        let mut group =
            json!({"id":id,"project":project,"operation":operation,"reason":reason,"count":count});
        let query = format!("{operation} {reason}");
        let goal = source
            .get("goal")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let task = format!("{operation} {goal}");
        if let Some((source, mark)) = lessons::latest(entries)
            .take_while(|_| Instant::now() < deadline)
            .find(|(_, m)| {
                let linked = m.text("failure").is_some_and(|f| f.starts_with(&key));
                m.text("lesson").is_some()
                    && (m.text("failure") == Some(&id) && lessons::current(vault, m).is_some()
                        || lessons::applicable_fix(vault, project, &query, &task, linked, m))
            })
        {
            group["fix"] = json!(mark.text("lesson"));
            if mark.text("failure").is_some_and(|f| f.starts_with(&key)) {
                group["remembered"] = json!(source);
            }
        } else {
            let words = search::content_words(&query);
            if let Some(checked) = decisions.get_or_init(|| fixes(vault, deadline))
                && Instant::now() < deadline
            {
                if let Some(fix) = checked
                    .items
                    .iter()
                    .find(|f| f.project == project && words.iter().all(|w| f.words.contains(w)))
                {
                    group["fix"] = json!(fix.path);
                } else if checked.incomplete.contains(project) {
                    group["fixUnavailable"] = json!(true);
                }
            } else {
                group["fixUnavailable"] = json!(true);
            }
        }
        groups.push(group);
    }
    groups
}
