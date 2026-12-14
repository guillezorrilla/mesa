//! packages/core/src/phone/serve/answer.ts `answerCall`: one call from the phone answered through
//! the owners the CLI's commands use, or the message of the error the original throws.
//!
//! shortcut: only the calls below answer yet; the listener stays the original's (phone_pair.rs
//! `serve`) until every call does. The rest are listed in rust/MAP.md's Phone row.

use serde_json::{Value, json};

use crate::dispatch::Call;

/// `answerCall(deps, call)` for a call phone_rpc.rs checked.
pub fn answer(call: &Call, asked: &Value) -> Result<Value, String> {
    let method = asked["method"].as_str().unwrap_or_default();
    match method {
        "sessions" => sessions(call),
        _ => Err(format!(
            "mesa phone serve does not answer {method} in Rust yet"
        )),
    }
}

/// `sessions`: the phone's rows (boardRows). shortcut: an empty board only (board.rs `empty`).
fn sessions(call: &Call) -> Result<Value, String> {
    crate::board::empty(call)
        .ok_or("mesa phone serve does not answer sessions over records in Rust yet")?;
    Ok(json!({"rows": []}))
}
