//! `git fix` (git/hook-fix.ts `fixPreCommit`): `git hook run --ignore-missing pre-commit` in the
//! checkout; a passing hook hands nothing over, a Git without `git hook run` is usage. A failing
//! hook is handed to an agent (handToAgent), which git/resolve.rs holds inline: that stays the
//! original's until handToAgent has one owner.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};

/// hook-fix.ts HOOK_TIMEOUT_MS: 5 minutes, in seconds.
const HOOK_SECONDS: u64 = 300;

pub fn answer(call: &Call, checkout: Value) -> Option<ExitCode> {
    let json = call.json;
    let cwd = checkout["path"].as_str().unwrap_or_default();
    let args = ["hook", "run", "--ignore-missing", "pre-commit"];
    let hook = match crate::git::command::command(cwd, &args, HOOK_SECONDS) {
        Ok(hook) => hook,
        Err(failed) => return Some(failed.print(json)),
    };
    if hook.ok {
        let text = "the pre-commit hook passes; nothing was handed over";
        return Some(say_data(json, &json!({"passed": true}), text));
    }
    if hook
        .detail()
        .is_some_and(|d| d.contains("'hook' is not a git command"))
    {
        let version = crate::git::command::git(cwd, &["--version"]).and_then(Result::ok);
        let name = version.map_or("this git".to_owned(), |v| {
            crate::shared::formats::schema::js_trim(&v).to_owned()
        });
        let message = format!("{name} has no git hook run (Git 2.36 or later has it)");
        return Some(usage_error(json, &message));
    }
    None
}
