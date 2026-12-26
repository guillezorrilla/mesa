//! Codex's account calls through a short-lived `codex app-server` (ADR-0038, as orca runs them):
//! `account/rateLimits/read` for its Plan limits and reset credits, and
//! `account/rateLimitResetCredit/consume` to spend one. Codex uses its own login; Mesa never
//! reads its token.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc::RecvTimeoutError;

use serde_json::{Value, json};

use crate::shared::programs::line_process::LineProcess;
use crate::usage::limits::reading::NoReading;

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

/// Why a call has no result, and whether Codex may have acted on it all the same.
pub struct NoResult {
    pub why: NoReading,
    pub may_have_acted: bool,
}

/// A call that never reached Codex, or one it has no method for: it acted on nothing.
fn not_asked(why: NoReading) -> NoResult {
    NoResult {
        why,
        may_have_acted: false,
    }
}

fn no_answer(why: &str) -> NoReading {
    ("unavailable", format!("Codex did not answer: {why}"))
}

/// JSON-RPC's code for a method the server does not have.
const NO_METHOD: i64 = -32601;

/// What an error answer to `method` means: a Codex too old for it, signed out, or its own words.
fn refused(method: &str, code: i64, error: &Value) -> NoReading {
    if code == NO_METHOD {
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
fn answer(codex: &LineProcess, id: i64, method: &str) -> Result<Value, NoResult> {
    loop {
        let line = codex.next_line().map_err(|e| NoResult {
            why: match e {
                RecvTimeoutError::Timeout => no_answer(&format!("no reply in {CALL_S} s")),
                RecvTimeoutError::Disconnected => no_answer("it exited"),
            },
            may_have_acted: true,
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
            Some(code) => Err(NoResult {
                why: refused(method, code, error),
                may_have_acted: code != NO_METHOD,
            }),
        };
    }
}

/// `initialize`, `initialized`, then `method` with `params`: its result, or why there is none.
fn ask(method: &str, params: Value) -> Result<Value, NoResult> {
    crate::profile::managed::rules::on("usage.polling.codex")
        .and_then(|()| crate::profile::managed::agents::starts("codex"))
        .map_err(|refused| not_asked(("unavailable", refused.message)))?;
    let mut command = Command::new("codex");
    command
        .args(ARGS)
        .stdin(Stdio::piped())
        .stderr(Stdio::null());
    let mut codex = LineProcess::start(&mut command, CALL_S)
        .map_err(|e| not_asked(("unavailable", format!("codex did not start: {e}"))))?;
    let mut stdin = codex.stdin();
    let mut send = |message: Value| match stdin.as_mut().map(|s| writeln!(s, "{message}")) {
        Some(Ok(())) => Ok(()),
        _ => Err(no_answer("its input closed")),
    };
    let client = json!({"name": "mesa", "version": env!("CARGO_PKG_VERSION")});
    // Until `method` itself is sent, Codex has acted on nothing.
    send(
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"clientInfo": client}}),
    )
    .map_err(not_asked)?;
    answer(&codex, 1, method).map_err(|e| not_asked(e.why))?;
    // One that does not arrive shows in the request after it.
    let _ = send(json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));
    send(json!({"jsonrpc": "2.0", "id": 2, "method": method, "params": params})).map_err(
        |why| NoResult {
            why,
            may_have_acted: true,
        },
    )?;
    answer(&codex, 2, method)
}

/// One read now: Codex's limits and reset credits, or why there are none.
pub fn read() -> Result<Value, NoReading> {
    let result = ask("account/rateLimits/read", json!({})).map_err(|e| e.why)?;
    crate::usage::limits::codex_snapshot::account_reading(&result)
        .ok_or(("no-data", "Codex's answer named no limit".into()))
}

/// Spends one reset credit under `key`, the attempt's idempotency key: Mesa's outcome word.
/// Codex resets at most once per key, so a retry with the same key never spends a second credit.
/// An outcome Mesa does not know is no result: the credit may be spent.
pub fn consume(key: &str) -> Result<&'static str, NoResult> {
    let result = ask(
        "account/rateLimitResetCredit/consume",
        json!({"idempotencyKey": key}),
    )?;
    match result["outcome"].as_str() {
        Some("reset") => Ok("reset"),
        Some("nothingToReset") => Ok("nothing-eligible"),
        Some("noCredit") => Ok("no-credit"),
        Some("alreadyRedeemed") => Ok("already-applied"),
        other => Err(NoResult {
            why: (
                "unavailable",
                format!(
                    "Codex answered an outcome Mesa does not know: {}",
                    other.unwrap_or("none")
                ),
            ),
            may_have_acted: true,
        }),
    }
}
