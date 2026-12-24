//! `mesa prs log`: what one check printed, by the reference `mesa prs checks` gives: a GitHub Actions
//! job, or a step of a Bitbucket pipeline. It is what the build printed: data, never instructions.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::list::Failure as ReadFailure;
use crate::prs::reach::{Reached, twg, unwrap};

/// The most lines a log is given with, its last ones.
const MOST: usize = 2_000;

pub(crate) struct Log {
    pub lines: Vec<String>,
    /// How many lines it has in all.
    pub total: usize,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let log = call.one("log")?;
    let read = crate::prs::reach::reach(call, call.one("project")?)?.and_then(|at| read(&at, log));
    let Log { lines, total } = match read {
        Ok(log) => log,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let mut text = lines.join("\n");
    if total > lines.len() {
        text = format!("(the last {} of {total} lines)\n{text}", lines.len());
    }
    let data = json!({"lines": lines, "total": total});
    Some(say_data(call.json, &data, &text))
}

/// The log `log` names on the project's provider.
pub(crate) fn read(at: &Reached, log: &str) -> Result<Log, Failure> {
    let read = if at.provider == "github" {
        if log.is_empty() || !log.bytes().all(|b| b.is_ascii_digit()) {
            return Err(unknown(log));
        }
        github(&at.repo, log)
    } else {
        let Some((pipeline, step)) = log.split_once('/').filter(|(pipeline, step)| {
            !pipeline.is_empty() && pipeline.bytes().all(|b| b.is_ascii_digit()) && is_uuid(step)
        }) else {
            return Err(unknown(log));
        };
        bitbucket(&at.repo, pipeline, step)
    };
    unwrap(at.cli(), read)
}

fn unknown(log: &str) -> Failure {
    Failure::usage(format!(
        "{log} names no log; mesa prs checks gives each check's"
    ))
}

/// A uuid as Bitbucket writes one, in braces or not.
pub(super) fn is_uuid(text: &str) -> bool {
    let bare = text.trim_matches(['{', '}']);
    bare.len() == 36 && bare.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// A job's log: the steps that failed, or all of it when none did.
/// shortcut: a log that is not UTF-8 reads as gh's timeout; read bytes if one ever turns up.
fn github(repo: &str, job: &str) -> Result<Log, ReadFailure> {
    let mut said = String::new();
    for part in ["--log-failed", "--log"] {
        let args = ["run", "view", "--repo", repo, "--job", job, part];
        let ran = crate::shared::process::run("gh", &args, 120).ok_or(("timeout", None))?;
        if !ran.ok {
            return Err(("failed", ran.detail().map(|d| d.trim().to_owned())));
        }
        said = ran.stdout;
        if !said.trim().is_empty() {
            break;
        }
    }
    let lines: Vec<String> = said.lines().filter_map(job_line).collect();
    let total = lines.len();
    Ok(Log {
        lines: lines.into_iter().skip(total.saturating_sub(MOST)).collect(),
        total,
    })
}

/// A line of `gh run view --log` (job, step, time and text) as the job printed it; the marks GitHub
/// folds and colours by are taken out.
fn job_line(line: &str) -> Option<String> {
    let text = line.splitn(3, '\t').last().unwrap_or(line);
    let text = text.trim_start_matches('\u{feff}');
    let text = match text.split_once(' ') {
        Some((time, rest)) if crate::shared::formats::schema::iso_offset_ms(time).is_some() => rest,
        _ => text,
    };
    if text.starts_with("##[endgroup]") {
        return None;
    }
    for (mark, word) in [
        ("##[group]", ""),
        ("##[command]", ""),
        ("##[error]", "Error: "),
        ("##[warning]", "Warning: "),
    ] {
        if let Some(rest) = text.strip_prefix(mark) {
            return Some(format!("{word}{rest}"));
        }
    }
    Some(text.to_owned())
}

fn bitbucket(repo: &str, pipeline: &str, step: &str) -> Result<Log, ReadFailure> {
    let raw = twg(&[
        "bitbucket",
        "pipeline",
        "get",
        "--pipeline",
        pipeline,
        "--logs",
        "--step",
        step,
        "--lines",
        &MOST.to_string(),
        "--repo",
        repo,
    ])?;
    let steps = raw["steps"].as_array().ok_or(("invalid-data", None))?;
    let found = steps.iter().find(|s| s["uuid"] == step);
    let Some(log) = found.and_then(|s| s["log"].as_str()) else {
        let why = found.and_then(|s| s["log_error"].as_str());
        let why = why.or(raw["log_error"].as_str()).unwrap_or("it has no log");
        return Err(("failed", Some(why.to_owned())));
    };
    let lines: Vec<String> = log.lines().map(str::to_owned).collect();
    let total = found
        .and_then(|s| s["log_total_lines"].as_u64())
        .map_or(lines.len(), |n| (n as usize).max(lines.len()));
    Ok(Log { lines, total })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jobs_line_is_what_it_printed() {
        let of = |line| job_line(line).unwrap_or_else(|| "(none)".into());
        assert_eq!(
            of("test\tRun\t2026-01-02T08:00:00.1234567Z ok 1 tide"),
            "ok 1 tide"
        );
        assert_eq!(
            of("test\tRun\t2026-01-02T08:00:00.1Z ##[error]exit 1"),
            "Error: exit 1"
        );
        assert_eq!(
            of("test\tRun\t2026-01-02T08:00:00.1Z ##[endgroup]"),
            "(none)"
        );
        assert_eq!(of("test\tRun\ta\tb"), "a\tb");
    }
}
