//! lib/cli-state.ts `cliState`: whether a signed-in CLI (gh, twg) can act here. `<cli> --version`
//! (5 s), then its auth check (10 s), which exits nonzero when no account is logged in. A CLI not
//! on PATH is `missing`; a run that times out or does not start is `None`, for the original.

use serde_json::{Value, json};

pub fn cli_state(cli: &str, auth: &[&str]) -> Option<Value> {
    if !crate::shared::programs::which::on_path(cli) {
        return Some(json!({"state": "missing"}));
    }
    let version = crate::shared::process::run(cli, &["--version"], 5)?;
    let signed_in = crate::shared::process::run(cli, auth, 10)?;
    if !version.ok {
        return Some(json!({"state": "unavailable", "reason": "failed"}));
    }
    let line = version.stdout.split('\n').next().unwrap_or_default();
    let state = if signed_in.ok {
        "ready"
    } else {
        "unauthenticated"
    };
    Some(json!({"state": state, "version": line}))
}
