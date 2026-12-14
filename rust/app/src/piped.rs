//! Commands that read stdin before anything else: `statusline` (statusline.rs), `decide` and
//! `decisions evaluate`.

use std::io::{IsTerminal, Read};
use std::process::ExitCode;

use serde_json::Value;

use crate::dispatch::Call;
use crate::output::usage_error;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // A terminal on stdin pipes nothing; bytes that are not UTF-8 read as Node decodes them.
    let input = read_stdin().unwrap_or_default();
    let text = String::from_utf8_lossy(&input);
    if call.name == "statusline" {
        return Some(crate::statusline::answer(call, &text));
    }
    // JSON.parse('') and whitespace alone throw, as does what serde_json cannot hold.
    let parsed = crate::js_json::parse(&text).flatten();
    match (call.name.as_str(), parsed) {
        ("decide", None) => Some(usage_error(
            json,
            r#"stdin is not JSON: pipe {"state": ..., "questions": [...]}"#,
        )),
        ("decide", Some(_)) => crate::decide::answer(call, &text),
        ("decisions evaluate", None) => Some(usage_error(
            json,
            r#"stdin is not JSON: pipe {"site": ..., ...}"#,
        )),
        ("decisions evaluate", Some(Value::Object(request))) => {
            crate::decision_evaluate::answer(call, &request)
        }
        ("decisions evaluate", Some(_)) => Some(usage_error(
            json,
            r#"stdin is not a JSON object: pipe {"site": ..., ...}"#,
        )),
        _ => None,
    }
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
