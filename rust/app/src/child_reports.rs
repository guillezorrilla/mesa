//! `mesa reports [session]` (reports/report-delivery.ts `list`, the CLI's commands/reports.ts):
//! the pending child reports and open questions, every parent's or one's, collected first from
//! the children's hook logs when reports are on. `--deliver` goes to the original.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data};
use crate::report_ledger as ledger;

/// The CLI's `line`: one pending report.
fn line(r: &Value) -> String {
    let s = |k: &str| r[k].as_str().unwrap_or_default();
    let more = |k: &str| match r[k].as_str().filter(|v| !v.is_empty()) {
        Some(v) => format!(" {v}"),
        None => String::new(),
    };
    let held = match r["heldUntil"].as_str().filter(|v| !v.is_empty()) {
        Some(until) if r["rides"] == true => {
            format!(" held until {until}, or with the next report")
        }
        Some(until) => format!(" held until {until}"),
        None => String::new(),
    };
    format!(
        "{} <- {} ({}) {}{}{}{} {}{held}",
        s("parent"),
        s("child"),
        s("childName"),
        s("kind"),
        more("outcome"),
        more("tool"),
        more("state"),
        s("at"),
    )
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    if call.values.given("deliver") {
        return None;
    }
    let dir = PathBuf::from(crate::profile::path(call, "sessions")?);
    let parent = call.one("session");
    if let Some(parent) = parent {
        match crate::records::find(&dir, parent)? {
            Ok(Some(_)) => {}
            Ok(None) => {
                let message = format!("no session {parent}; see mesa sessions");
                return Some(fail(call.json, "not_found", &message));
            }
            Err(()) => return None,
        }
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let enabled = config["sessions"]["childReports"].as_bool()?;
    let file = PathBuf::from(crate::profile::path(call, "reports")?);
    let read = if enabled {
        let records = ledger::reporting_records(&dir)?;
        let events = crate::profile::path(call, "events")?;
        let hold = config["sessions"]["reportHoldSeconds"].as_f64()?;
        crate::report_delivery::collect_all(&file, Path::new(&events), &records, hold)?
    } else {
        ledger::read(&file)?.map(|state| {
            let state = state.or_else(ledger::empty).unwrap_or_default();
            (
                state["pending"].as_array().cloned().unwrap_or_default(),
                state,
            )
        })
    };
    let (reports, state) = match read {
        Ok(read) => read,
        Err(message) => return Some(fail(call.json, "invalid_config", &message)),
    };
    let mine = |r: &&Value| parent.is_none_or(|p| r["parent"] == p);
    let reports: Vec<Value> = reports.iter().filter(mine).cloned().collect();
    let mut questions: Vec<Value> = state["questions"]
        .as_array()?
        .iter()
        .filter(|q| !crate::js_json::truthy(&q["answeredAt"]))
        .filter(mine)
        .cloned()
        .collect();
    for q in &questions {
        crate::collate::locale_cmp(q["at"].as_str()?, "")?;
    }
    questions.sort_by(|a, b| {
        let at = |q: &Value| q["at"].as_str().unwrap_or_default().to_owned();
        crate::collate::locale_cmp(&at(a), &at(b)).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut lines = vec![if enabled {
        "child reports: on".to_owned()
    } else {
        "child reports: off (sessions.childReports)".to_owned()
    }];
    lines.extend(reports.iter().map(line));
    lines.extend(questions.iter().map(|q| {
        let s = |k: &str| q[k].as_str().unwrap_or_default();
        format!(
            "{} <- {} ({}) asks {}",
            s("parent"),
            s("child"),
            s("childName"),
            s("id")
        )
    }));
    let data = json!({"enabled": enabled, "reports": reports, "questions": questions});
    Some(say_data(call.json, &data, &lines.join("\n")))
}
