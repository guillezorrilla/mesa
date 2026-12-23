//! `mesa worktrees stale`: a project's finished linked worktrees (worktrees/cleanup/scan.rs), as data and as
//! text. One whose facts cannot be read is only counted.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::shared::formats::js_json::number;
use crate::shared::formats::schema::js_trim;
use crate::worktrees::cleanup::progress::Progress;
use crate::worktrees::cleanup::scan::{Rule, Scan, scan};
use crate::worktrees::sizes::{format_bytes, total_bytes};

/// `--idle` when it is not given.
const IDLE_DAYS: u64 = 7;

/// `--idle`, or the CLI's usage error.
pub(crate) fn idle_days(call: &Call) -> Result<u64, ExitCode> {
    match crate::sessions::record::lookups::whole_flag(call, "idle") {
        Some(code) => Err(code),
        None => Ok(call
            .values
            .value("idle")
            .and_then(|v| js_trim(v).parse().ok())
            .unwrap_or(IDLE_DAYS)),
    }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(stale(call).unwrap_or_else(|code| code))
}

fn stale(call: &Call) -> Result<ExitCode, ExitCode> {
    let project = call.arg("project");
    let idle_days = idle_days(call)?;
    let progress = Progress::start(call, project, "scan");
    let scan = scan(
        call,
        project,
        &Rule {
            idle_days,
            only: &[],
            unattended: false,
        },
        |done, total, rows| progress.step(json!({"done": done, "total": total, "rows": rows})),
    )?;
    let mut data = json!({
        "project": project,
        "idleDays": idle_days,
        "rows": scan.rows,
        "totalBytes": number(total_bytes(&scan.rows)),
        "unknown": scan.unknown,
    });
    if let Some(base) = &scan.base {
        data["base"] = json!(base);
    }
    Ok(say_data(call.json, &data, &text(&scan)))
}

/// A scan as text: a line per worktree, then what they free and how many were not read.
pub(crate) fn text(scan: &Scan) -> String {
    let mut lines: Vec<String> = scan
        .rows
        .iter()
        .map(|r| {
            let s = |key: &str| r[key].as_str().unwrap_or_default();
            format!(
                "{}  {}  {}  last active {}  {}",
                s("branch"),
                s("reason"),
                r["sizeBytes"]
                    .as_f64()
                    .map_or("size unknown".to_owned(), format_bytes),
                s("lastActivity"),
                s("path"),
            )
        })
        .collect();
    lines.push(match scan.rows.len() {
        0 => "nothing to clean up".to_owned(),
        n => format!(
            "{n} finished, frees {}",
            format_bytes(total_bytes(&scan.rows))
        ),
    });
    if scan.unknown > 0 {
        lines.push(format!("{} could not be read, left out", scan.unknown));
    }
    lines.join("\n")
}
