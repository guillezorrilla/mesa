//! Codex's account calls through a short-lived `codex app-server` (ADR-0038, as orca runs them):
//! `account/rateLimits/read` for its Plan limits and reset credits, and
//! `account/rateLimitResetCredit/consume` to spend one. Codex uses its own login; Mesa never
//! reads its token.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc::RecvTimeoutError;

use serde_json::{Value, json};

use crate::shared::line_process::LineProcess;
use crate::usage::reading::NoReading;

/// orca's short-lived probe: nothing approved, no plugins loaded.
const ARGS: [&str; 5] = [
    "-c",
    "approval_policy=never",
    "-c",
    "features.plugins=false",
    "app-server",
];
/// How long a call may take, its start included.
const CALL_S: u64 = 30;
/// The status of a call Codex never answered: whether it acted is unknown.
pub const NO_ANSWER: &str = "no-answer";

fn no_answer(why: &str) -> NoReading {
    (NO_ANSWER, format!("Codex did not answer: {why}"))
}

/// What an error answer to `method` means: a Codex too old for it, signed out, or its own words.
fn refused(method: &str, code: i64, error: &Value) -> NoReading {
    if code == -32601 {
        return (
            "unavailable",
            format!("this Codex has no {method}; update Codex"),
        );
    }
    let said = error["message"].as_str().unwrap_or("an error").to_owned();
    let lower = said.to_lowercase();
    let signed_out = ["401", "unauthorized", "not logged in", "log in", "login"]
        .iter()
        .any(|w| lower.contains(w));
    if signed_out {
        ("not-signed-in", "Not signed in".into())
    } else {
        ("unavailable", said)
    }
}

/// The result of request `id` in `codex`'s output, or why there is none; `method` for the words.
fn answer(codex: &LineProcess, id: i64, method: &str) -> Result<Value, NoReading> {
    loop {
        let line = codex.next_line().map_err(|e| match e {
            RecvTimeoutError::Timeout => no_answer(&format!("no reply in {CALL_S} s")),
            RecvTimeoutError::Disconnected => no_answer("it exited"),
        })?;
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message["id"] != id {
            continue;
        }
        let error = &message["error"];
        return match error["code"].as_i64() {
            None => Ok(message["result"].clone()),
            Some(code) => Err(refused(method, code, error)),
        };
    }
}

/// `initialize`, `initialized`, then `method` with `params`: its result, or why there is none.
fn ask(method: &str, params: Value) -> Result<Value, NoReading> {
    let mut command = Command::new("codex");
    command
        .args(ARGS)
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    let mut codex = LineProcess::start(&mut command, CALL_S)
        .map_err(|e| ("unavailable", format!("codex did not start: {e}")))?;
    let mut stdin = codex.stdin();
    let mut send = |message: Value| match stdin.as_mut().map(|s| writeln!(s, "{message}")) {
        Some(Ok(())) => Ok(()),
        _ => Err(no_answer("its input closed")),
    };
    let client = json!({"name": "mesa", "version": env!("CARGO_PKG_VERSION")});
    send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"clientInfo": client}}),
    )?;
    answer(&codex, 1, method)?;
    // One that does not arrive shows in the request after it.
    let _ = send(json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));
    send(json!({"jsonrpc": "2.0", "id": 2, "method": method, "params": params}))?;
    answer(&codex, 2, method)
}

/// One read now: Codex's limits and reset credits, or why there are none.
pub fn read() -> Result<Value, NoReading> {
    let result = ask("account/rateLimits/read", json!({})).map_err(|(status, reason)| {
        // A read acts on nothing, so one with no answer is simply unavailable.
        (
            if status == NO_ANSWER {
                "unavailable"
            } else {
                status
            },
            reason,
        )
    })?;
    crate::usage::codex_snapshot::account_reading(&result)
        .ok_or(("no-data", "Codex's answer named no limit".into()))
}

/// Spends one reset credit under `key`, the attempt's idempotency key: Mesa's outcome word.
/// Codex resets at most once per key, so a retry with the same key never spends a second credit.
pub fn consume(key: &str) -> Result<&'static str, NoReading> {
    let result = ask(
        "account/rateLimitResetCredit/consume",
        json!({"idempotencyKey": key}),
    )?;
    match result["outcome"].as_str() {
        Some("reset") => Ok("reset"),
        Some("nothingToReset") => Ok("nothing-eligible"),
        Some("noCredit") => Ok("no-credit"),
        Some("alreadyRedeemed") => Ok("already-applied"),
        other => Err((
            "unavailable",
            format!(
                "Codex answered an outcome Mesa does not know: {}",
                other.unwrap_or("none")
            ),
        )),
    }
}
