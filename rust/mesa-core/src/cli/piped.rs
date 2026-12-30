//! Commands that read stdin before anything else: `statusline` (usage/statusline.rs), `decide` and
//! `decisions evaluate`.

use std::io::{IsTerminal, Read};
use std::process::ExitCode;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::usage_error;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // A terminal on stdin pipes nothing; bytes that are not UTF-8 read as Node decodes them.
    let input = read_stdin().unwrap_or_default();
    let text = String::from_utf8_lossy(&input);
    if call.name == "statusline" {
        return Some(crate::usage::statusline::answer(call, &text));
    }
    // JSON.parse('') and whitespace alone throw, as does what serde_json cannot hold.
    let parsed = crate::shared::formats::js_json::parse(&text).flatten();
    // The rest is `decisions evaluate`, the only other command that comes here.
    match (call.name == "decide", parsed) {
        (true, None) => Some(usage_error(
            json,
            r#"stdin is not JSON: pipe {"state": ..., "questions": [...]}"#,
        )),
        (true, Some(_)) => crate::decisions::decide::answer(call, &text),
        (false, None) => Some(usage_error(
            json,
            r#"stdin is not JSON: pipe {"site": ..., ...}"#,
        )),
        (false, Some(Value::Object(request))) => crate::decisions::evaluate::answer(call, &request),
        (false, Some(_)) => Some(usage_error(
            json,
            r#"stdin is not a JSON object: pipe {"site": ..., ...}"#,
        )),
    }
}

pub(crate) fn read_stdin() -> Option<Vec<u8>> {
    read_stdin_up_to(u64::MAX)
}

pub(crate) fn read_stdin_up_to(bytes: u64) -> Option<Vec<u8>> {
    if let Some(asked) = crate::serve::served::stdin() {
        return asked;
    }
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return None;
    }
    let mut input = Vec::new();
    stdin.take(bytes).read_to_end(&mut input).ok()?;
    Some(input)
}

/// This process's stdin to its end, also what is typed in a terminal.
pub(crate) fn own_stdin() -> String {
    let mut text = Vec::new();
    match crate::serve::served::stdin() {
        Some(given) => text = given.unwrap_or_default(),
        None => {
            let _ = std::io::stdin().read_to_end(&mut text);
        }
    }
    String::from_utf8_lossy(&text).into_owned()
}
