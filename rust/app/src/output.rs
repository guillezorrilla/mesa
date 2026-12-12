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

/// A command's data with `--json`, else its text.
pub fn say_data(json: bool, data: &serde_json::Value, text: &str) -> ExitCode {
    if json {
        print(
            std::io::stdout().lock(),
            &json!({"ok": true, "data": data}).to_string(),
        );
    } else {
        print(std::io::stdout().lock(), text);
    }
    ExitCode::SUCCESS
}

/// `say_data` for data whose numbers are JS doubles, printed as JSON.stringify prints them.
pub fn say_js_data(json: bool, data: &serde_json::Value, text: &str) -> ExitCode {
    if json {
        let envelope = json!({"ok": true, "data": data});
        print(
            std::io::stdout().lock(),
            &crate::js_json::compact(&envelope),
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
    let exit = match code {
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
    };
    let mut failed = json!({"ok": false, "error": {"code": code, "message": message}});
    if let Some(details) = details {
        failed["error"]["details"] = details;
    }
    if json {
        print(std::io::stdout().lock(), &failed.to_string());
    } else {
        print(std::io::stderr().lock(), message);
    }
    ExitCode::from(exit)
}

/// A `MesaError('usage', message)`: exit code 2.
pub fn usage_error(json: bool, message: &str) -> ExitCode {
    fail(json, "usage", message)
}
