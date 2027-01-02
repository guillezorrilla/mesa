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

thread_local! {
    static CAPTURE: std::cell::RefCell<Option<Option<serde_json::Value>>> = const { std::cell::RefCell::new(None) };
}

/// `f`, a command answered with --json inside another's (a vault server's tool), its envelope
/// kept instead of printed: `None` when `f` leaves the case to the original.
pub fn captured(f: impl FnOnce() -> Option<ExitCode>) -> Option<serde_json::Value> {
    CAPTURE.with(|c| *c.borrow_mut() = Some(None));
    let answered = f();
    let envelope = CAPTURE.with(|c| c.borrow_mut().take()).flatten();
    let _ = answered?;
    envelope
}

/// Whether `envelope` was kept by `captured` instead of printed.
fn kept(envelope: &serde_json::Value) -> bool {
    CAPTURE.with(|c| {
        let mut c = c.borrow_mut();
        let keeping = c.is_some();
        if keeping {
            *c = Some(Some(envelope.clone()));
        }
        keeping
    })
}

/// A command's text, its data the same text.
pub fn say(json: bool, text: &str) -> ExitCode {
    if json && kept(&json!({"ok": true, "data": text})) {
        return ExitCode::SUCCESS;
    }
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
    // The envelope is written around the data: a usage report is too large to copy for it.
    if json && CAPTURE.with(|c| c.borrow().is_some()) {
        kept(&json!({"ok": true, "data": data}));
    } else if json {
        let data = crate::shared::formats::js_json::compact(data);
        print(
            std::io::stdout().lock(),
            &format!("{{\"ok\":true,\"data\":{data}}}"),
        );
    } else {
        print(std::io::stdout().lock(), text);
    }
    ExitCode::SUCCESS
}

/// `say_data` with --json for `data` with `rows` first in it: they are too many to hold as JSON.
pub fn say_rows<T: serde::Serialize>(rows: &[T], data: &serde_json::Value) -> ExitCode {
    let capturing = CAPTURE.with(|c| c.borrow().is_some());
    let rest = crate::shared::formats::js_json::compact(data);
    let comma = if rest == "{}" { "" } else { "," };
    if capturing {
        let mut whole = serde_json::Map::from_iter([("rows".to_owned(), json!(rows))]);
        whole.extend(data.as_object().cloned().unwrap_or_default());
        kept(&json!({"ok": true, "data": whole}));
        return ExitCode::SUCCESS;
    }
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    // A closed pipe is the reader's choice, as in `print`.
    let _ = write!(out, "{{\"ok\":true,\"data\":{{\"rows\":")
        .and_then(|()| serde_json::to_writer(&mut out, rows).map_err(Into::into))
        .and_then(|()| writeln!(out, "{comma}{}}}", &rest[1..]))
        .and_then(|()| out.flush());
    ExitCode::SUCCESS
}

thread_local! {
    static LAST_FAILURE: std::cell::RefCell<Option<(String, String)>> = const { std::cell::RefCell::new(None) };
}

thread_local! {
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `f` with its failures kept (last_failure) but not said: a command run inside another's
/// answer, as a hook starts a capture run, whose refusal is a warning nobody prints.
pub fn quietly<R>(f: impl FnOnce() -> R) -> R {
    // Kept as it was, for one inside another.
    let was = QUIET.with(|q| q.replace(true));
    let out = f();
    QUIET.with(|q| q.set(was));
    out
}

/// The code and message of the last failure this process said, for a caller that records why
/// the command it ran failed (a capture's claim released).
pub fn last_failure() -> Option<(String, String)> {
    LAST_FAILURE.with(|last| last.borrow().clone())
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
    LAST_FAILURE.with(|last| *last.borrow_mut() = Some((code.to_owned(), message.to_owned())));
    if QUIET.with(|q| q.get()) {
        return exit;
    }
    let message = &*in_sandbox(code, message);
    let mut failed = json!({"ok": false, "error": {"code": code, "message": message}});
    if let Some(details) = details {
        failed["error"]["details"] = details;
    }
    if json && kept(&failed) {
        return exit;
    }
    if json {
        print(std::io::stdout().lock(), &failed.to_string());
    } else {
        print(std::io::stderr().lock(), message);
    }
    exit
}

/// `message`, with what to do when Codex's sandbox is why the command failed: it keeps mesa from
/// writing its own files, so a lock or a write is refused wherever it comes, and the same command
/// run with escalated permissions is outside it. Codex names its sandbox in the environment.
fn in_sandbox<'a>(code: &str, message: &'a str) -> std::borrow::Cow<'a, str> {
    let sandboxed = std::env::var_os("CODEX_SANDBOX").is_some_and(|name| !name.is_empty());
    let its_own = matches!(
        code,
        "usage"
            | "not_found"
            | "guardrail_blocked"
            | "needs_approval"
            | "managed_blocked"
            | "managed_invalid"
    );
    if !sandboxed || its_own {
        return message.into();
    }
    format!("{message}\nMesa cannot write its files in Codex's sandbox: run the same command again asking for escalated permissions.").into()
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
    let held = crate::shared::formats::js_json::held_text(message);
    if held.is_string() {
        return fail_with(json, code, held.as_str().unwrap_or_default(), details);
    }
    let lossy = crate::shared::formats::js_json::held_lossy(message);
    LAST_FAILURE.with(|last| *last.borrow_mut() = Some((code.to_owned(), lossy.clone())));
    if QUIET.with(|q| q.get()) {
        return exit_of(code);
    }
    let mut failed = json!({"ok": false, "error": {"code": code, "message": held}});
    if let Some(details) = details {
        failed["error"]["details"] = details;
    }
    if json && kept(&failed) {
        return exit_of(code);
    }
    if json {
        print(
            std::io::stdout().lock(),
            &crate::shared::formats::js_json::compact(&failed),
        );
    } else {
        print(std::io::stderr().lock(), &lossy);
    }
    exit_of(code)
}

/// `warning` put in a command's `data` and on the last line of its `text`.
pub fn add_warning(data: &mut serde_json::Value, text: &mut String, warning: Option<String>) {
    if let Some(warning) = warning {
        text.push_str(&format!("\nwarning: {warning}"));
        data["warning"] = serde_json::json!(warning);
    }
}

/// Several warnings as one, for `add_warning`.
pub fn joined(warnings: &[String]) -> Option<String> {
    (!warnings.is_empty()).then(|| warnings.join("; "))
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

    pub fn usage(message: impl Into<String>) -> Failure {
        Failure::new("usage", message)
    }

    pub fn internal(message: impl Into<String>) -> Failure {
        Failure::new("internal", message)
    }

    pub fn with(mut self, details: serde_json::Value) -> Failure {
        self.details = Some(details);
        self
    }

    /// The code in `details.reason`, which says more than `code`.
    pub fn reason(&self) -> Option<&str> {
        self.details.as_ref()?["reason"].as_str()
    }

    /// The command's answer: `runCli`'s failure output.
    pub fn answer(&self, json: bool) -> ExitCode {
        fail_with(json, self.code, &self.message, self.details.clone())
    }
}
