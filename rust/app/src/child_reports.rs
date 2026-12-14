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
    let config = match crate::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    if config["sessions"]["childReports"] != true {
        let message =
            "child reports are off; turn them on with mesa config set sessions.childReports true";
        return Some(fail(call.json, "usage", message));
    }
    let file = PathBuf::from(crate::profile::path_of(call, "reports"));
    let events = PathBuf::from(crate::profile::path_of(call, "events"));
    let Some(records) = ledger::reporting_records(dir) else {
        return Some(fail(call.json, "internal", &unlisted(dir)));
    };
    // ConfigSchema gives reportHoldSeconds a number.
    let hold = config["sessions"]["reportHoldSeconds"]
        .as_f64()
        .unwrap_or_default();
    // shortcut: a due report needs the board's Faro placement of its parent and a typed send;
    // that pass is the original's until idle delivery (sessions/input/idle-delivery.ts) is ported.
    let due = crate::report_delivery::due_dry(&file, &events, &records, hold, None);
    if due.is_some_and(|due| !due.is_empty()) {
        return None;
    }
    let held = match collected(&file, &events, &records, hold) {
        Ok((collected, _)) => collected,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    // Reports that came due since the look above: the original's pass collects again and types them.
    if !crate::report_delivery::due_now(&held).is_empty() {
        return None;
    }
    let text: Vec<String> = held.iter().map(line).collect();
    let data = json!({"deliveries": [], "held": held});
    Some(say_data(call.json, &data, &text.join("\n")))
}

/// `collectAll`, or core's error for a ledger that is not JSON or does not read.
fn collected(
    file: &Path,
    events: &Path,
    records: &[Value],
    hold: f64,
) -> Result<(Vec<Value>, Value), crate::output::Failure> {
    match crate::report_delivery::collect_all(file, events, records, hold) {
        Some(Ok(read)) => Ok(read),
        Some(Err(message)) => Err(crate::output::Failure::new("invalid_config", message)),
        None => Err(unread(file)),
    }
}

/// The reports ledger that did not read or change: readFileSync's error, else its schema's.
fn unread(file: &Path) -> crate::output::Failure {
    let shown = file.display().to_string();
    match crate::state::read_text(file) {
        Err(failure) => failure,
        Ok(_) => {
            crate::output::Failure::new("invalid_config", format!("{shown}: (root): Invalid input"))
        }
    }
}

/// `unlisted` for the sessions folder.
fn unlisted(dir: &Path) -> String {
    crate::units::profile_paths::unlisted(&dir.display().to_string())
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
    let dir = PathBuf::from(crate::profile::path_of(call, "sessions"));
    if call.values.given("deliver") {
        return deliver(call, &dir);
    }
    let parent = call.one("session");
    if let Some(parent) = parent {
        match crate::records::find(&dir, parent) {
            Some(Ok(Some(_))) => {}
            Some(Ok(None)) => {
                let message = format!("no session {parent}; see mesa sessions");
                return Some(fail(call.json, "not_found", &message));
            }
            _ => {
                let failure = crate::units::profile_paths::unreadable(&dir, parent);
                return Some(failure.answer(call.json));
            }
        }
    }
    let config = match crate::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // ConfigSchema gives both settings their defaults.
    let enabled = config["sessions"]["childReports"] == true;
    let file = PathBuf::from(crate::profile::path_of(call, "reports"));
    let read = if enabled {
        let Some(records) = ledger::reporting_records(&dir) else {
            return Some(fail(call.json, "internal", &unlisted(&dir)));
        };
        let events = crate::profile::path_of(call, "events");
        let hold = config["sessions"]["reportHoldSeconds"]
            .as_f64()
            .unwrap_or_default();
        collected(&file, Path::new(&events), &records, hold)
    } else {
        match ledger::read(&file) {
            Some(Ok(state)) => {
                let state = state.or_else(ledger::empty).unwrap_or_default();
                Ok((
                    state["pending"].as_array().cloned().unwrap_or_default(),
                    state,
                ))
            }
            Some(Err(message)) => Err(crate::output::Failure::new("invalid_config", message)),
            None => Err(unread(&file)),
        }
    };
    let (reports, state) = match read {
        Ok(read) => read,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let mine = |r: &&Value| parent.is_none_or(|p| r["parent"] == p);
    let reports: Vec<Value> = reports.iter().filter(mine).cloned().collect();
    let mut questions: Vec<Value> = state["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|q| !crate::js_json::truthy(&q["answeredAt"]))
        .filter(mine)
        .cloned()
        .collect();
    questions.sort_by(|a, b| {
        let at = |q: &Value| q["at"].as_str().unwrap_or_default().to_owned();
        crate::collate::locale_cmp(&at(a), &at(b))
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
