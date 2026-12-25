//! A read that failed: why, and what the provider's CLI said (cli-read.ts `unwrap`).

use serde_json::Value;

use crate::cli::output::Failure;

/// Why a read failed (`failed`, `invalid-data`) and what the CLI said.
pub type ReadFailure = (&'static str, Option<String>);

/// `runJson`'s read of one CLI: its stdout as JSON, else `failed` with what it said (execFile's
/// message when it said nothing) or `invalid-data`.
pub fn json_of(ran: crate::shared::process::Ran) -> Result<Value, ReadFailure> {
    match crate::shared::formats::js_json::parse(&stdout_of(ran)?) {
        Some(Some(raw)) => Ok(raw),
        _ => Err(("invalid-data", None)),
    }
}

/// One CLI's stdout as it is, else `failed` with what it said.
pub fn stdout_of(ran: crate::shared::process::Ran) -> Result<String, ReadFailure> {
    if ran.ok {
        Ok(ran.stdout)
    } else {
        Err(("failed", ran.detail().map(str::to_owned)))
    }
}

/// `unwrap`: a read's value, or its failure naming the CLI and where to fix it. `refused` is what
/// was asked, not the CLI: its detail is the whole message.
pub fn unwrap<T>(cli: &str, read: Result<T, ReadFailure>) -> Result<T, Failure> {
    read.map_err(|(reason, detail)| {
        let detail = detail.filter(|d| !d.is_empty());
        if reason == "refused" {
            return Failure::usage(detail.unwrap_or_default());
        }
        let detail = detail.map(|d| format!(": {d}"));
        let detail = detail.unwrap_or_default();
        Failure::internal(format!("{cli} {reason}{detail}; see mesa prs setup"))
    })
}
