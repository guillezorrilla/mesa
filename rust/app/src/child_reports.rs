//! `mesa reports [session]` (reports/report-delivery.ts `list`, the CLI's commands/reports.ts):
//! the pending child reports and open questions, every parent's or one's, collected first from
//! the children's hook logs when reports are on. `--deliver` (`deliver`) answers a pass with
//! nothing due; one with a report due types it into an idle parent, which is the original's.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data};
use crate::report_ledger as ledger;

/// `deliver` with nothing due: every report held, so no parent is typed into.
fn deliver(call: &Call, dir: &Path) -> Option<ExitCode> {
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    if config["sessions"]["childReports"] != true {
        let message =
            "child reports are off; turn them on with mesa config set sessions.childReports true";
        return Some(fail(call.json, "usage", message));
    }
    let file = PathBuf::from(crate::profile::path(call, "reports")?);
    let events = PathBuf::from(crate::profile::path(call, "events")?);
    let records = ledger::reporting_records(dir)?;
    let hold = config["sessions"]["reportHoldSeconds"].as_f64()?;
    // shortcut: a due report needs the board's Faro placement of its parent and a typed send;
    // that pass is the original's until idle delivery (sessions/input/idle-delivery.ts) is ported.
    if !crate::report_delivery::due_dry(&file, &events, &records, hold, None)?.is_empty() {
        return None;
    }
    let held = match crate::report_delivery::collect_all(&file, &events, &records, hold)? {
        Ok((collected, _)) => collected,
        Err(message) => return Some(fail(call.json, "invalid_config", &message)),
    };
    // Reports that came due since the look above: the original's pass collects again and types them.
    if !crate::report_delivery::due_now(&held).is_empty() {
        return None;
    }
    let text: Vec<String> = held.iter().map(line).collect();
    let data = json!({"deliveries": [], "held": held});
    Some(say_data(call.json, &data, &text.join("\n")))
}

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
    let dir = PathBuf::from(crate::profile::path(call, "sessions")?);
    if call.values.given("deliver") {
        return deliver(call, &dir);
    }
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
