//! `mesa check` (checks/check.ts `runCheck`, check-text.ts `checkText`): the project's own check
//! from its mesa.yaml, once approved, run in the checkout asked for, else the calling session's
//! folder, else the project's; its whole output kept in the profile's checks/, and one line when it
//! passes, or only its errors and the log's path when it fails (exit 1).

use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};

/// `CHECK_TIMEOUT_SECONDS`: 20 minutes.
pub(crate) const CHECK_TIMEOUT_SECONDS: u64 = 1_200;
/// The marker the check's shell prints last, with the command's exit status.
const EXIT_MARK: &str = "__mesa_check_exit=";
const MAX_LINES: usize = 40;
const MAX_CHARS: usize = 4_000;

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(run(call).unwrap_or_else(|code| code))
}

fn run(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let name = call.arg("project");
    let seconds = match call.values.value("timeout") {
        None => CHECK_TIMEOUT_SECONDS,
        Some(given) => {
            let n = crate::shared::formats::js_json::number_of(given);
            if !(n.fract() == 0.0 && (1.0..=9_007_199_254_740_991.0).contains(&n)) {
                let shown = crate::shared::formats::js_json::number_text(n);
                let message = format!("the timeout is whole seconds, 1 or more, not {shown}");
                return Err(usage_error(json, &message));
            }
            n as u64
        }
    };
    crate::projects::registry::open_project(call, name)?;
    let registry = crate::projects::registry::registry_read(Path::new(
        &crate::profile::context::path_of(call, "registry"),
    ))
    .map_err(|f| f.answer(json))?;
    let (dir, command) = approved(&registry, name).map_err(|f| f.answer(json))?;
    let folder = match call.values.value("checkout").filter(|c| !c.is_empty()) {
        Some(checkout) => {
            let at = crate::sessions::record::opened::absolute(checkout)
                .unwrap_or_else(|| checkout.to_owned());
            crate::git::command::resolve_checkout(&registry, name, Some(&at))
                .map_err(|f| f.print(json))?
        }
        None => {
            let caller =
                crate::receipts::record_scope::caller_found(call).map_err(|f| f.answer(json))?;
            // sessionFolder: the caller's own folder, else its worktree's, when it works on this project.
            caller
                .filter(|r| r.get("project").is_some_and(|p| p == name))
                .and_then(|r| {
                    let own = r.get("cwd").and_then(Value::as_str);
                    own.or_else(|| r.get("worktree")?["path"].as_str())
                        .map(str::to_owned)
                })
                .filter(|f| !f.is_empty())
                .unwrap_or_else(|| dir.to_owned())
        }
    };
    let data = execute(call, name, &command, &folder, seconds, None).map_err(|f| f.answer(json))?;
    let ok = data["ok"] == true;
    let text = check_text(&data);
    let code = say_data(json, &Value::Object(data), &text);
    Ok(if ok { code } else { ExitCode::from(1) })
}

pub(crate) fn approved<'a>(
    registry: &'a [Value],
    name: &str,
) -> Result<(&'a str, String), Failure> {
    let entry = registry.iter().find(|e| e["name"] == name).ok_or_else(|| {
        Failure::new(
            "not_found",
            format!("no project named {name}; see mesa projects"),
        )
    })?;
    let dir = entry["path"].as_str().unwrap_or_default();
    let file = crate::projects::registry::project_full(dir)?;
    let Some(command) = file["check"].as_str().filter(|c| !c.is_empty()) else {
        let message = format!(
            "project {name} has no check: set one with mesa projects set {name} check \"<command>\""
        );
        return Err(Failure::usage(message));
    };
    // A check from the repository runs on this machine, so only once a person approved it (ADR-0013).
    if let Some(failure) = crate::projects::trust::unapproved(&file, entry, "check") {
        return Err(failure);
    }
    Ok((dir, command.to_owned()))
}

pub(crate) fn execute(
    call: &Call,
    name: &str,
    command: &str,
    folder: &str,
    seconds: u64,
    cancelled: Option<&dyn Fn() -> bool>,
) -> Result<Map<String, Value>, Failure> {
    let started = crate::shared::state::now_ms();
    // Keep the closing parenthesis off any trailing shell comment.
    let line = format!("(\n{command}\n) 2>&1");
    let ran = match cancelled {
        Some(stop) => {
            crate::shared::process::run_group("/bin/sh", &["-c", &line], seconds, folder, stop)
        }
        None => crate::shared::process::run_in(
            "/bin/sh",
            &["-c".to_owned(), format!("{line}; echo \"{EXIT_MARK}$?\"")],
            seconds,
            folder,
            &[],
            &[],
        ),
    };
    let duration_ms = crate::shared::state::now_ms() - started;
    let printed = ran.as_ref().map_or(String::new(), |r| {
        if r.ok {
            r.stdout.clone()
        } else {
            format!("{}{}", r.stdout, r.stderr)
        }
    });
    // A process group reports its actual status. Output can continue after its shell exits.
    let at = if cancelled.is_none() {
        printed.rfind(EXIT_MARK)
    } else {
        None
    };
    let exit_code = if cancelled.is_some() {
        ran.as_ref().and_then(|r| r.code).map(f64::from)
    } else {
        at.filter(|_| ran.as_ref().is_some_and(|r| r.ok)).map(|i| {
            crate::shared::formats::js_json::number_of(crate::shared::formats::schema::js_trim(
                &printed[i + EXIT_MARK.len()..],
            ))
        })
    };
    let output = at.map_or(printed.as_str(), |i| &printed[..i]);
    let timed_out =
        ran.as_ref().and_then(|r| r.code).is_none() && duration_ms >= (seconds * 1000) as i64;
    let stopped = match &ran {
        _ if exit_code.is_some() || timed_out => None,
        None => Some("/bin/sh did not start".to_owned()),
        Some(r) => Some(
            r.detail()
                .unwrap_or_default()
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(200)
                .collect(),
        ),
    };
    let checks = crate::profile::context::path_of(call, "checks");
    if let Err(e) = std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&checks)
    {
        return Err(Failure::internal(crate::shared::state::node_error(
            &e, "mkdir", &checks,
        )));
    }
    let log = format!("{checks}/{}.log", crate::tasks::create::short_id());
    if crate::shared::state::write_atomic(Path::new(&log), output.as_bytes(), 0o600).is_none() {
        return Err(Failure::internal(format!("could not write {log}")));
    }
    let ok = exit_code == Some(0.0);
    let (errors, more) = if ok
        || stopped.as_deref() == Some(crate::shared::process::OUTPUT_OVERFLOW)
        || cancelled.is_some_and(|stop| stop())
    {
        (Vec::new(), 0)
    } else {
        check_errors(output)
    };
    let mut data = Map::new();
    data.insert("ok".into(), json!(ok));
    data.insert("project".into(), json!(name));
    data.insert("command".into(), json!(command));
    data.insert("folder".into(), json!(folder));
    if let Some(code) = exit_code {
        data.insert(
            "exitCode".into(),
            crate::shared::formats::js_json::number(code),
        );
    }
    if timed_out {
        data.insert("timedOut".into(), json!(true));
    }
    if let Some(why) = &stopped {
        data.insert("stopped".into(), json!(why));
    }
    data.insert("durationMs".into(), json!(duration_ms));
    data.insert("log".into(), json!(log));
    data.insert("errors".into(), json!(errors));
    data.insert("more".into(), json!(more));
    Ok(data)
}

/// check-text.ts `checkText`: one line, then the errors when it failed.
fn check_text(r: &Map<String, Value>) -> String {
    let ms = r["durationMs"].as_f64().unwrap_or_default();
    let seconds = crate::shared::formats::js_json::number_text((ms / 100.0).round() / 10.0);
    let (command, log) = (
        r["command"].as_str().unwrap_or_default(),
        r["log"].as_str().unwrap_or_default(),
    );
    if r["ok"] == true {
        return format!("check passed: {command} ({seconds} s); log {log}");
    }
    let how = if r.contains_key("timedOut") {
        "timed out".to_owned()
    } else if let Some(code) = r.get("exitCode").and_then(Value::as_f64) {
        format!(
            "exited {}",
            crate::shared::formats::js_json::number_text(code)
        )
    } else {
        let why = r
            .get("stopped")
            .and_then(Value::as_str)
            .unwrap_or("no exit status");
        format!("stopped: {why}")
    };
    let mut lines = vec![format!(
        "check failed: {command} {how} ({seconds} s); log {log}"
    )];
    lines.extend(crate::worktrees::preview::words(&r["errors"]));
    let more = r["more"].as_u64().unwrap_or_default();
    if more > 0 {
        lines.push(format!("({more} more lines in the log)"));
    }
    lines.join("\n")
}

/// `ERROR_LINE`: /error|fail|\u{2717}|\u{d7}|panic|traceback|expected|TS\d{4}/i.
fn error_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    let words = [
        "error",
        "fail",
        "\u{2717}",
        "\u{d7}",
        "panic",
        "traceback",
        "expected",
    ];
    words.iter().any(|w| lower.contains(w))
        || lower
            .as_bytes()
            .windows(6)
            .any(|w| w.starts_with(b"ts") && w[2..].iter().all(u8::is_ascii_digit))
}

/// `checkErrors`: each error line with the one before it, each text once, at most 40 lines and
/// 4,000 characters, or the last 40 lines when none reads as an error; and how many were left out.
fn check_errors(output: &str) -> (Vec<String>, usize) {
    let all: Vec<&str> = output
        .strip_suffix('\n')
        .unwrap_or(output)
        .split('\n')
        .collect();
    let mut hits: Vec<usize> = (0..all.len())
        .filter(|i| error_line(all[*i]))
        .flat_map(|i| [i.checked_sub(1), Some(i)])
        .flatten()
        .collect();
    hits.sort_unstable();
    hits.dedup();
    let picked: Vec<&str> = if hits.is_empty() {
        let kept: Vec<&str> = all
            .into_iter()
            .filter(|l| !crate::shared::formats::schema::js_trim(l).is_empty())
            .collect();
        kept[kept.len().saturating_sub(MAX_LINES)..].to_vec()
    } else {
        hits.into_iter().map(|i| all[i]).collect()
    };
    let mut unique: Vec<&str> = Vec::new();
    for line in picked {
        if !unique.contains(&line) {
            unique.push(line);
        }
    }
    let mut lines = Vec::new();
    let mut chars = 0;
    for line in &unique {
        let length = line.encode_utf16().count();
        if lines.len() == MAX_LINES || chars + length + 1 > MAX_CHARS {
            break;
        }
        lines.push((*line).to_owned());
        chars += length + 1;
    }
    let more = unique.len() - lines.len();
    (lines, more)
}

#[cfg(test)]
mod tests {
    use super::check_errors;

    #[test]
    fn keeps_each_error_with_the_line_before_it_once() {
        let output =
            "compiling\nsrc/a.ts(1,2): error TS2322: bad\nok\nstep\nFAIL x\nstep\nFAIL x\n";
        let (lines, more) = check_errors(output);
        assert_eq!(
            lines,
            [
                "compiling",
                "src/a.ts(1,2): error TS2322: bad",
                "step",
                "FAIL x"
            ]
        );
        assert_eq!(more, 0);
    }

    #[test]
    fn without_errors_it_keeps_the_last_forty_lines() {
        let output: String = (0..50).map(|i| format!("line {i}\n")).collect();
        let (lines, more) = check_errors(&output);
        assert_eq!((lines.len(), lines[0].as_str(), more), (40, "line 10", 0));
        assert!(super::error_line("TS2345 here") && !super::error_line("ts12"));
    }
}
