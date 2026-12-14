//! Commands that read stdin before anything else: `statusline`, `decide` and `decisions evaluate`.
//! Once stdin is read, a case left to the original gets those same bytes as its stdin
//! (`original::run_with_stdin`). A terminal on stdin goes to the original unread.

use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{say_data, usage_error};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    if call.name == "statusline" {
        // Under the user's own status line command (NESTED_STATUS_LINE_VAR), nothing.
        if std::env::var_os("MESA_STATUS_LINE").is_some_and(|v| !v.is_empty()) {
            return Some(blank_line(json));
        }
        // The calling session's cost reads the session records.
        if crate::profile::window_id().is_some() {
            return None;
        }
    }
    let input = read_stdin()?;
    let declined = || Some(crate::original::run_with_stdin(&args(), &input));
    let Ok(text) = std::str::from_utf8(&input) else {
        return declined();
    };
    // JSON.parse('') and whitespace alone throw; serde reads every text JSON.parse reads alike
    // as JSON, but not every one the other way (a lone surrogate), so its refusals go there.
    let blank = text.chars().all(|c| matches!(c, ' ' | '\t' | '\n' | '\r'));
    match call.name.as_str() {
        "decide" if blank => Some(usage_error(
            json,
            r#"stdin is not JSON: pipe {"state": ..., "questions": [...]}"#,
        )),
        "decisions evaluate" if blank => Some(usage_error(
            json,
            r#"stdin is not JSON: pipe {"site": ..., ...}"#,
        )),
        "decisions evaluate" => match crate::js_json::parse(text) {
            Some(None) => Some(usage_error(
                json,
                r#"stdin is not JSON: pipe {"site": ..., ...}"#,
            )),
            Some(Some(Value::Object(request))) => {
                crate::decision_evaluate::answer(call, &request).or_else(declined)
            }
            Some(Some(_)) => Some(usage_error(
                json,
                r#"stdin is not a JSON object: pipe {"site": ..., ...}"#,
            )),
            None => declined(),
        },
        "decide" => crate::decide::answer(call, text).or_else(declined),
        "statusline" => match user_line_files(text) {
            Some(files) if !files.iter().any(|f| f.exists()) => Some(blank_line(json)),
            _ => declined(),
        },
        _ => declined(),
    }
}

/// No user status line and no session: an empty line.
fn blank_line(json: bool) -> ExitCode {
    let data = json!({"line": "", "user": null, "session": null, "estimatedCostUsd": null});
    say_data(json, &data, "")
}

/// `userStatusLineCommand`'s settings files, for the project the payload names (its
/// workspace.project_dir, else its cwd, else this process's): with none of them, no user line.
/// `None` for a payload serde cannot read.
fn user_line_files(text: &str) -> Option<Vec<PathBuf>> {
    let cwd = std::env::current_dir().ok()?;
    let input: Option<Value> = if text.trim_matches([' ', '\t', '\n', '\r']).is_empty() {
        None
    } else {
        Some(serde_json::from_str(text).ok()?)
    };
    let dir = input.as_ref().filter(|i| !i.is_null()).and_then(|i| {
        let named = &i["workspace"]["project_dir"];
        let dir = if named.is_null() { &i["cwd"] } else { named };
        dir.as_str().filter(|d| !d.is_empty())
    });
    let project = dir.map_or(cwd, |d| Path::new(d).to_path_buf());
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let claude = std::env::var("CLAUDE_CONFIG_DIR")
        .ok()
        .filter(|d| !d.is_empty())
        .map_or_else(|| Path::new(&home).join(".claude"), PathBuf::from);
    Some(vec![
        project.join(".claude/settings.local.json"),
        project.join(".claude/settings.json"),
        claude.join("settings.json"),
    ])
}

pub(crate) fn read_stdin() -> Option<Vec<u8>> {
    if let Some(asked) = crate::served::stdin() {
        return asked;
    }
    let mut stdin = std::io::stdin();
    if stdin.is_terminal() {
        return None;
    }
    let mut input = Vec::new();
    stdin.read_to_end(&mut input).ok()?;
    Some(input)
}

fn args() -> Vec<std::ffi::OsString> {
    std::env::args_os().skip(1).collect()
}
