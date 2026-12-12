//! `mesa reports` (reports/report-delivery.ts `list` over report-ledger.ts) of a profile with
//! no session records: nothing to collect, so the ledger keeps only when collecting began. A
//! ledger that holds reports, questions or explicit reports, `--deliver`, and any profile with
//! records go to the original.

use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data};
use crate::schema::*;
use crate::state::{Change, change_json, read_json};

/// The `State` schema of report-ledger.ts, with every report and question list empty.
fn ledger_schema() -> S {
    let none = || def(Only(json!({})), json!({}));
    obj(vec![
        ("since", opt(text())),
        ("offsets", def(record(num(f64::MIN, f64::MAX)), json!({}))),
        ("active", def(record(text()), json!({}))),
        ("ended", def(list(text()), json!([]))),
        ("pending", empty_list()),
        ("explicit", none()),
        ("questions", empty_list()),
        ("latest", none()),
    ])
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    if call.values.given("deliver") || !crate::profile::no_records(call)? {
        return None;
    }
    if let Some(parent) = call.one("session") {
        let message = format!("no session {parent}; see mesa sessions");
        return Some(fail(call.json, "not_found", &message));
    }
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let enabled = config["sessions"]["childReports"].as_bool()?;
    let file = PathBuf::from(crate::profile::path(call, "reports")?);
    if enabled {
        // `collect` with no records: only `since` stays.
        change_json::<(), ()>(&file, |current| {
            let Some(Some(state)) = parse(&ledger_schema(), current) else {
                return match current {
                    None => Change::Next(empty(json!(crate::state::now_iso())), ()),
                    Some(_) => Change::Original,
                };
            };
            let since = state
                .get("since")
                .cloned()
                .unwrap_or_else(|| json!(crate::state::now_iso()));
            Change::Next(empty(since), ())
        })?
        .ok()?;
    } else if let Some(state) = read_json(&file)? {
        // `ledger.pending()` and `open()`: a file that does not validate is the original's.
        parse(&ledger_schema(), Some(&state))?;
    }
    let data = json!({"enabled": enabled, "reports": [], "questions": []});
    let text = if enabled {
        "child reports: on"
    } else {
        "child reports: off (sessions.childReports)"
    };
    Some(say_data(call.json, &data, text))
}

/// The ledger with nothing collected since `since`.
fn empty(since: Value) -> Value {
    json!({"since": since, "offsets": {}, "active": {}, "ended": [], "pending": [], "explicit": {}, "questions": [], "latest": {}})
}
