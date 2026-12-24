//! What each session's children report and ask, on its board row.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;

/// Each child's newest report that says something, and the children asking a question.
pub(crate) type CrewReports = (Map<String, Value>, Vec<String>);

/// reports/report-delivery.ts `latestReports(ctx, false)` and `askingChildren`: each child's newest
/// report as last written (an explicit one from before `latest` was kept still counts), and the
/// children with a question no one answered; `None` when the ledger does not read.
pub(crate) fn crew_reports(
    call: &Call,
) -> Option<Result<CrewReports, crate::cli::output::Failure>> {
    let file = crate::profile::context::path(call, "reports")?;
    let state = match crate::reports::ledger::read(Path::new(&file))? {
        Ok(Some(state)) => state,
        Ok(None) => return Some(Ok((Map::new(), Vec::new()))),
        Err(message) => {
            let failure = crate::cli::output::Failure::new("invalid_config", message);
            return Some(Err(failure));
        }
    };
    let mut latest = state["explicit"].as_object().cloned().unwrap_or_default();
    for (child, report) in state["latest"].as_object().into_iter().flatten() {
        latest.insert(child.clone(), report.clone());
    }
    let asking = crate::reports::ledger::open_questions(&state)
        .filter_map(|q| q["child"].as_str().map(str::to_owned))
        .collect();
    Some(Ok((latest, asking)))
}

/// withCrewNews with no reports ledger: a coordinator's settled progress hidden, a child's task title.
pub(super) fn crew_news(
    rows: Vec<Value>,
    tasks: &[Value],
    latest: &Map<String, Value>,
    asking: &[String],
) -> Vec<Value> {
    let first_line = |t: &str| {
        crate::shared::formats::schema::js_trim(t)
            .split('\n')
            .next()
            .unwrap_or_default()
            .trim_end_matches('\r')
            .to_owned()
    };
    let mut settled: Vec<(String, String)> = Vec::new();
    for task in tasks {
        let Some(coordinator) = task["coordinator"].as_str() else {
            continue;
        };
        let reported = task["worker"]
            .as_str()
            .filter(|w| !w.is_empty())
            .and_then(|w| latest.get(w)?["at"].as_str());
        let at = reported
            .filter(|s| !s.is_empty())
            .or(task["startedAt"].as_str().filter(|s| !s.is_empty()))
            .or(task["createdAt"].as_str())
            .unwrap_or_default()
            .to_owned();
        match settled.iter_mut().find(|(c, _)| c == coordinator) {
            Some((_, last)) => {
                if at > *last {
                    *last = at;
                }
            }
            None => settled.push((coordinator.to_owned(), at)),
        }
    }
    for task in tasks {
        if !["succeeded", "failed", "cancelled"]
            .contains(&task["state"].as_str().unwrap_or_default())
        {
            let coordinator = task["coordinator"].as_str().unwrap_or_default();
            settled.retain(|(c, _)| c != coordinator);
        }
    }
    rows.into_iter()
        .map(|mut row| {
            if row["managed"] != true {
                return row;
            }
            let id = row["id"].as_str().unwrap_or_default().to_owned();
            if let (Some(progress), Some((_, over))) = (
                row["progress"]["at"].as_str(),
                settled.iter().find(|(c, _)| *c == id),
            ) && !over.is_empty()
                && progress <= over.as_str()
                && let Some(map) = row.as_object_mut()
            {
                map.shift_remove("progress");
            }
            let reports = matches!(&row["parentNow"], Value::String(p) if !p.is_empty());
            if reports
                && let Some(task) = row["task"].as_str().filter(|t| !t.is_empty())
                && let Some(spec) = tasks
                    .iter()
                    .find(|t| t["id"] == task)
                    .and_then(|t| t["spec"].as_str())
            {
                let title = first_line(spec);
                if !title.is_empty() {
                    row["taskTitle"] = json!(title);
                }
            }
            if reports {
                if let Some(report) = latest
                    .get(&id)
                    .and_then(crate::sessions::board::crew::crew_report)
                {
                    row["report"] = report;
                }
                if asking.contains(&id) {
                    row["asking"] = json!(true);
                }
            }
            row
        })
        .collect()
}
