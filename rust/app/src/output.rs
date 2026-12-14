//! What `runCli` prints: the JSON envelope on stdout with `--json`, else the text on stdout or
//! the error's message on stderr.

use std::io::Write;
use std::process::ExitCode;

use serde_json::json;

/// `--json` before any `--`, scanned before parsing so a parse error honours it too.
pub fn json_requested(args: &[String]) -> bool {
    args.iter()
        .take_while(|a| *a != "--")
        .any(|a| a == "--json")
}

fn print(mut out: impl Write, text: &str) {
    // A closed pipe is the reader's choice; the exit code still says what happened.
    let _ = writeln!(out, "{text}");
}

/// A command's text, its data the same text.
pub fn say(json: bool, text: &str) -> ExitCode {
    if json {
        print(
            std::io::stdout().lock(),
            &json!({"ok": true, "data": text}).to_string(),
        );
    } else {
        print(std::io::stdout().lock(), text);
    }
    ExitCode::SUCCESS
}

/// A command's data with `--json` (its numbers as JSON.stringify prints them), else its text.
pub fn say_data(json: bool, data: &serde_json::Value, text: &str) -> ExitCode {
    if json {
        print(
            std::io::stdout().lock(),
            &crate::js_json::compact(&json!({"ok": true, "data": data})),
        );
    } else {
        print(std::io::stdout().lock(), text);
    }
    ExitCode::SUCCESS
}

/// A `MesaError(code, message)`, with its exit code from EXIT_CODES in core's lib/result.ts.
pub fn fail(json: bool, code: &str, message: &str) -> ExitCode {
    fail_with(json, code, message, None)
}

/// `fail` with the error's `details`, which only the JSON envelope carries.
pub fn fail_with(
    json: bool,
    code: &str,
    message: &str,
    details: Option<serde_json::Value>,
) -> ExitCode {
    let exit = exit_of(code);
    let mut failed = json!({"ok": false, "error": {"code": code, "message": message}});
    if let Some(details) = details {
        failed["error"]["details"] = details;
    }
    if json {
        print(std::io::stdout().lock(), &failed.to_string());
    } else {
        print(std::io::stderr().lock(), message);
    }
    exit
}

/// EXIT_CODES in core's lib/result.ts.
fn exit_of(code: &str) -> ExitCode {
    ExitCode::from(match code {
        "usage" => 2,
        "not_found" => 3,
        "invalid_config" => 4,
        "guardrail_blocked" => 5,
        "tmux_unavailable" => 6,
        "agent_unavailable" => 7,
        "locked" => 8,
        "timeout" => 9,
        "needs_approval" => 10,
        _ => 1,
    })
}

/// `fail_with` for a message held as js_json::text_of holds a JS string: JSON escapes its lone
/// surrogates, stderr has U+FFFD for them.
pub fn fail_held(
    json: bool,
    code: &str,
    message: &str,
    details: Option<serde_json::Value>,
) -> ExitCode {
    let held = crate::js_json::held_text(message);
    if held.is_string() {
        return fail_with(json, code, held.as_str().unwrap_or_default(), details);
    }
    let mut failed = json!({"ok": false, "error": {"code": code, "message": held}});
    if let Some(details) = details {
        failed["error"]["details"] = details;
    }
    if json {
        print(std::io::stdout().lock(), &crate::js_json::compact(&failed));
    } else {
        print(
            std::io::stderr().lock(),
            &crate::js_json::held_lossy(message),
        );
    }
    exit_of(code)
}

/// A `MesaError('usage', message)`: exit code 2.
pub fn usage_error(json: bool, message: &str) -> ExitCode {
    fail(json, "usage", message)
}

/// A thrown `MesaError` (or another error, as `toFail` reads it: internal), carried up to the
/// command that answers with it.
#[derive(Debug, Clone)]
pub struct Failure {
    pub code: &'static str,
    pub message: String,
    pub details: Option<serde_json::Value>,
}

impl Failure {
    pub fn new(code: &'static str, message: impl Into<String>) -> Failure {
        Failure {
            code,
            message: message.into(),
            details: None,
        }
    }

    pub fn internal(message: impl Into<String>) -> Failure {
        Failure::new("internal", message)
    }

    pub fn with(mut self, details: serde_json::Value) -> Failure {
        self.details = Some(details);
        self
    }

    /// The command's answer: `runCli`'s failure output.
    pub fn answer(&self, json: bool) -> ExitCode {
        fail_with(json, self.code, &self.message, self.details.clone())
    }
}
