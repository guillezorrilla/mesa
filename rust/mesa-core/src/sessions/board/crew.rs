//! `mesa sessions <id> --children` (sessions/service/inspect.ts `crew` over board/crew.ts
//! `crewOf`): the board rows that report to the session now, oldest first, each with its branch,
//! its newest report that says something (reports/report-delivery.ts `latestReports`, the
//! children's news collected into reports.json first when reports are on), and its diff counts
//! against its base. The phone's crew call reads it through the command (phone/answer/crew.rs).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};

/// The crew of session `id`, whose record sessions/record/lookups.rs found; as an agent in a window reads it
/// (agentCrewRow) when `agent_view`.
pub fn answer(call: &Call, id: &str, agent_view: bool) -> Option<ExitCode> {
    let rows = match crate::sessions::board::look::rows(call, "all")? {
        Ok(rows) => rows,
        Err(failed) => return Some(failed.print(call.json)),
    };
    let latest = match latest_reports(call)? {
        Ok(latest) => latest,
        Err(message) => return Some(fail(call.json, "invalid_config", &message)),
    };
    let mut crew = crew_of(rows, id, &latest, |child| diff_of(call, child));
    let dir = crate::profile::context::path(call, "sessions")?;
    for row in &mut crew {
        crate::reports::delivery::filter_replies(Path::new(&dir), row.as_object_mut()?, Some(id));
    }
    let text = if crew.is_empty() {
        format!("session {id} has no children; start one with mesa worker")
    } else {
        let cells: Vec<Vec<String>> = crew.iter().map(line).collect();
        let cells: Vec<Vec<&str>> = cells
            .iter()
            .map(|r| r.iter().map(String::as_str).collect())
            .collect();
        crate::cli::columns::columns(&cells).join("\n")
    };
    let data: Vec<Value> = if agent_view {
        crew.iter().map(agent_crew_row).collect()
    } else {
        crew
    };
    Some(say_data(call.json, &json!(data), &text))
}

/// agent-view.ts `agentCrewRow`: the board row's few fields, its newest report and its diff.
fn agent_crew_row(s: &Value) -> Value {
    let mut row = crate::cli::commands::agent_row(s);
    for key in ["report", "diff"] {
        if crate::shared::formats::js_json::truthy(&s[key]) {
            row[key] = s[key].clone();
        }
    }
    row
}

/// One crew row as the CLI lists it: label, state, branch, +added -removed, newest report.
fn line(s: &Value) -> Vec<String> {
    let label = s
        .as_object()
        .map(crate::sessions::record::store::label)
        .unwrap_or_default();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let diff = &s["diff"];
    let diff = if diff.is_object() {
        format!("+{} -{}", diff["added"], diff["removed"])
    } else {
        "-".into()
    };
    let report = &s["report"];
    let report = if report.is_object() {
        let message = text(&report["message"]);
        let first: Vec<&str> = message.split('\n').take(2).collect();
        format!(
            "{} {}: {}",
            text(&report["kind"]),
            text(&report["at"]),
            first.join(" ")
        )
    } else {
        "no report yet".into()
    };
    let branch = s["branch"].as_str().unwrap_or("-").to_owned();
    vec![label, text(&s["lastState"]["state"]), branch, diff, report]
}

/// `latestReports(ctx)`: with reports on, every child's news collected (no hold) and written;
/// then each child's newest report that says something, an explicit one standing in for none.
/// Core's error for a ledger that does not read.
pub fn latest_reports(call: &Call) -> Option<Result<Map<String, Value>, String>> {
    let file = crate::profile::context::path(call, "reports")?;
    let file = Path::new(&file);
    // configIfAny: a config that is not there or does not load is none.
    let config =
        crate::profile::config::load(Path::new(&crate::profile::context::path(call, "config")?));
    let on = config
        .flatten()
        .is_some_and(|c| c["sessions"]["childReports"] == true);
    let state = if on {
        let dir = crate::profile::context::path(call, "sessions")?;
        let records = crate::reports::ledger::reporting_records(Path::new(&dir))?;
        let events = crate::profile::context::path(call, "events")?;
        match crate::reports::delivery::collect_all(file, Path::new(&events), &records, 0.0)? {
            Ok((_, state)) => Some(state),
            Err(message) => return Some(Err(message)),
        }
    } else {
        match crate::reports::ledger::read(file)? {
            Ok(state) => state,
            Err(message) => return Some(Err(message)),
        }
    };
    let state = state.unwrap_or_default();
    let mut latest = state["explicit"].as_object().cloned().unwrap_or_default();
    for (child, report) in state["latest"].as_object().into_iter().flatten() {
        latest.insert(child.clone(), report.clone());
    }
    Some(Ok(latest))
}

/// `crewOf`: `parent`'s children among `rows` (managed, reporting to it now), oldest first, each
/// without its board report, with its branch, its newest report from `latest`, and `diff_of`'s
/// counts for one with a project's checkout.
pub fn crew_of(
    rows: Vec<Value>,
    parent: &str,
    latest: &Map<String, Value>,
    diff_of: impl Fn(&str) -> Option<Value>,
) -> Vec<Value> {
    let mut children: Vec<Value> = rows
        .into_iter()
        .filter(|r| r["managed"] == true && r["parentNow"] == parent)
        .collect();
    children.sort_by(|a, b| {
        let at = |r: &Value| r["startedAt"].as_str().unwrap_or_default().to_owned();
        crate::shared::text::collate::locale_cmp(&at(a), &at(b))
    });
    children
        .into_iter()
        .map(|mut row| {
            let id = row["id"].as_str().unwrap_or_default().to_owned();
            if let Some(map) = row.as_object_mut() {
                map.shift_remove("report");
            }
            row["branch"] = branch(&row);
            if let Some(report) = latest.get(&id).and_then(crew_report) {
                row["report"] = report;
            }
            // lifecycle.ts `diffable`: a managed session on a project.
            if row["project"] != crate::sessions::start::launch::GENERAL
                && let Some(diff) = diff_of(&id)
            {
                row["diff"] = diff;
            }
            row
        })
        .collect()
}

/// labels.ts `sessionBranch`, null for none.
pub fn branch(row: &Value) -> Value {
    [
        &row["gitBranch"],
        &row["worktree"]["branch"],
        &row["pending"]["branch"],
    ]
    .into_iter()
    .find(|b| crate::shared::formats::js_json::truthy(b))
    .cloned()
    .unwrap_or(Value::Null)
}

/// `crewReport`: a report that says something, cut to what a crew row keeps.
pub fn crew_report(said: &Value) -> Option<Value> {
    if !crate::shared::formats::js_json::truthy(&said["message"]) {
        return None;
    }
    let mut out = json!({"kind": said["kind"], "at": said["at"], "message": said["message"]});
    for key in ["outcome", "question", "details"] {
        if crate::shared::formats::js_json::truthy(&said[key]) {
            out[key] = said[key].clone();
        }
    }
    Some(out)
}

/// inspect.ts `diff` counted (git/diff.ts `diffCounts`); none for a checkout that cannot be read.
fn diff_of(call: &Call, child: &str) -> Option<Value> {
    let read = crate::cli::output::quietly(|| {
        crate::sessions::diff::read(call, child, None, &Default::default())
    });
    let (_, patch) = read.ok()?;
    crate::git::command::diff_counts(&patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_reads_a_crew_row_with_its_report_and_diff() {
        let row = json!({"id": "c1", "project": "lantern", "agent": "claude", "managed": true,
            "kind": "worker", "lastState": {"state": "working", "confidence": 0.8}, "alive": true,
            "startedAt": "2026-01-01T00:00:00.000Z", "gitBranch": "session/c1", "cwd": "/x",
            "report": {"kind": "done", "message": "ok"}, "diff": null});
        let read = agent_crew_row(&row);
        assert_eq!(read["branch"], "session/c1");
        assert_eq!(read["report"]["kind"], "done");
        assert!(read.get("diff").is_none() && read.get("cwd").is_none());
    }

    #[test]
    fn crew_is_the_children_oldest_first_with_their_news() {
        let row = |id: &str, at: &str, parent: &str| {
            json!({"id": id, "managed": true, "parentNow": parent, "startedAt": at,
                "project": "p", "report": {"kind": "old"}, "worktree": {"branch": format!("b-{id}")}})
        };
        let rows = vec![
            row("b", "2026-01-02", "c"),
            row("a", "2026-01-01", "c"),
            row("x", "2026-01-01", "other"),
        ];
        let mut latest = Map::new();
        latest.insert(
            "a".into(),
            json!({"kind": "done", "at": "t", "message": "ok", "outcome": ""}),
        );
        latest.insert(
            "b".into(),
            json!({"kind": "finished", "at": "t", "message": ""}),
        );
        let crew = crew_of(rows, "c", &latest, |_| {
            Some(json!({"added": 1, "removed": 2}))
        });
        assert_eq!(crew.len(), 2);
        assert_eq!(crew[0]["id"], "a");
        assert_eq!(
            crew[0]["report"],
            json!({"kind": "done", "at": "t", "message": "ok"})
        );
        assert!(crew[1].get("report").is_none());
        assert_eq!(crew[1]["branch"], "b-b");
        assert_eq!(crew[1]["diff"]["removed"], 2);
    }
}
