//! lib/cli-state.ts `cliState`: whether a signed-in CLI (gh, twg) can act here. `<cli> --version`
//! (5 s), then its auth check (10 s), which exits nonzero when no account is logged in. A CLI not
//! on PATH is `missing`; a run that times out or does not start is `None`, for the original.

use serde_json::{Value, json};

pub fn cli_state(cli: &str, auth: &[&str]) -> Option<Value> {
    let signed_in = || Some(crate::shared::process::run(cli, auth, 10)?.ok);
    cli_state_with(cli, signed_in)
}

/// `cli_state` with what the auth check said, for a caller that ran it.
pub fn cli_state_with(cli: &str, signed_in: impl FnOnce() -> Option<bool>) -> Option<Value> {
    if !crate::shared::programs::which::on_path(cli) {
        return Some(json!({"state": "missing"}));
    }
    let version = crate::shared::process::run(cli, &["--version"], 5)?;
    let signed_in = signed_in()?;
    if !version.ok {
        return Some(json!({"state": "unavailable", "reason": "failed"}));
    }
    let line = version.stdout.split('\n').next().unwrap_or_default();
    let state = if signed_in {
        "ready"
    } else {
        "unauthenticated"
    };
    Some(json!({"state": state, "version": line}))
}
