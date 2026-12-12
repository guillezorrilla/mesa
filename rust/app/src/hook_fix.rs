//! `git fix` (git/hook-fix.ts `fixPreCommit`) of a checkout with no pre-commit hook to run: `git
//! hook run --ignore-missing pre-commit` passes, so nothing is handed over. A hook file, a hook
//! named in git's config, or a run that fails go to the original, which runs the hook itself.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::git::{git, git_within};
use crate::output::say_data;

pub fn answer(call: &Call, checkout: Value) -> Option<ExitCode> {
    let cwd = checkout["path"].as_str()?;
    // Where git looks for it, core.hooksPath included; a file there (run or not) is the original's.
    let hook = git(cwd, &["rev-parse", "--git-path", "hooks/pre-commit"])?.ok()?;
    if Path::new(cwd)
        .join(crate::schema::js_trim(&hook))
        .symlink_metadata()
        .is_ok()
    {
        return None;
    }
    // Newer Git also runs hooks its config names (hook.<name>.command).
    if git(cwd, &["config", "--get-regexp", r"^hook\."])?.is_ok() {
        return None;
    }
    // Nothing to run, so this has no effect; a Git without `git hook run` fails it.
    git_within(cwd, &["hook", "run", "--ignore-missing", "pre-commit"], 300)?.ok()?;
    let text = "the pre-commit hook passes; nothing was handed over";
    Some(say_data(call.json, &json!({"passed": true}), text))
}
