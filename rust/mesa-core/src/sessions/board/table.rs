//! The board's rows as the table the CLI prints, with each session's time.

use serde_json::Value;

use crate::sessions::board::pull_requests::branch_of;

/// The CLI's text for the rows: one line each, its columns aligned.
pub fn text(rows: &[Value], archived: bool) -> Option<String> {
    let mut cells: Vec<Vec<String>> = Vec::new();
    for s in rows {
        let name = if s["managed"] == false {
            s["id"].as_str()?.to_owned()
        } else {
            crate::sessions::record::store::label(s.as_object()?)
        };
        let indent = "  ".repeat(s["depth"].as_u64().unwrap_or(0) as usize);
        // A foreign row's folder may be in no project.
        let project = s["project"].as_str().unwrap_or_default();
        let project_label = crate::sessions::record::store::project_label(project);
        let place = match branch_of(s) {
            Some(branch) => format!("{project_label} ({branch})"),
            None if !project.is_empty() => project_label.to_owned(),
            None => "-".into(),
        };
        let agent = s["agent"].as_str()?;
        let agent = if s["kind"] == "run" {
            format!("{agent} (run)")
        } else {
            agent.to_owned()
        };
        let state = s["lastState"]["state"].as_str()?;
        let state = if s["unread"] == true {
            format!("{state} (unread)")
        } else {
            state.to_owned()
        };
        let confidence = s["lastState"]["confidence"].as_f64()?;
        let context = match s["context"]["used"].as_f64() {
            Some(used) => format!("ctx {}%", js_round(used.clamp(0.0, 100.0))),
            None => "ctx -".into(),
        };
        let seconds = s["runningSeconds"].as_i64()?;
        let last = if s["managed"] != true {
            "not managed by mesa".to_owned()
        } else if archived && s["archivedAt"].is_string() {
            format!("archived {}", s["archivedAt"].as_str()?)
        } else if state == "queued" {
            format!("waiting on {}", s["after"].as_str().unwrap_or("undefined"))
        } else {
            s["lastOutput"].as_str().unwrap_or_default().to_owned()
        };
        cells.push(vec![
            format!("{indent}{name}"),
            place,
            agent,
            state,
            format!("{}%", js_round(confidence * 100.0)),
            crate::shared::formats::js_json::to_fixed(s["attention"].as_f64()?, 2),
            context,
            duration(seconds as f64),
            last,
        ]);
    }
    let rows: Vec<Vec<&str>> = cells
        .iter()
        .map(|c| c.iter().map(String::as_str).collect())
        .collect();
    Some(crate::cli::columns::columns(&rows).join("\n"))
}

/// Math.round: the nearest whole number, a half up.
fn js_round(x: f64) -> i64 {
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i64
}

/// duration: `42s`, `5m03s`, `2h07m`.
pub(crate) fn duration(seconds: f64) -> String {
    use crate::shared::formats::js_json::number_text as t;
    let (h, m, s) = (
        (seconds / 3600.0).floor(),
        (seconds / 60.0).floor() % 60.0,
        seconds % 60.0,
    );
    let two = |n: f64| format!("{:0>2}", t(n));
    let truthy = |n: f64| n != 0.0 && !n.is_nan();
    if truthy(h) {
        format!("{}h{}m", t(h), two(m))
    } else if truthy(m) {
        format!("{}m{}s", t(m), two(s))
    } else {
        format!("{}s", t(s))
    }
}
