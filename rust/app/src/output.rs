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

/// A `MesaError('usage', message)`: exit code 2.
pub fn usage_error(json: bool, message: &str) -> ExitCode {
    let failed = json!({"ok": false, "error": {"code": "usage", "message": message}});
    if json {
        print(std::io::stdout().lock(), &failed.to_string());
    } else {
        print(std::io::stderr().lock(), message);
    }
    ExitCode::from(2)
}
