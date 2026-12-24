//! `mesa git diff`: a checkout's working or staged patch, or with `--base` everything it holds that
//! the base lacks, of the whole checkout or of the paths named.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::git::branch_diff::Refusal;
use crate::git::command::Look;

/// `None` when git did not answer.
pub fn answer(call: &Call, checkout: Value) -> Option<Result<ExitCode, Failure>> {
    let paths = call.rest("paths");
    for path in paths {
        if let Err(why) = git_path::port::relative_file_path(path.clone()) {
            return Some(Err(Failure::usage(why)));
        }
    }
    let given = |flag: &str| call.values.given(flag);
    let look = Look {
        paths,
        full: given("full"),
        ignore_space: given("ignore-whitespace"),
    };
    let diff = match call.values.value("base") {
        Some(_) if given("staged") || given("untracked") => {
            let why = "--base already has staged changes and new files; pass it alone";
            return Some(Err(Failure::usage(why)));
        }
        Some(base) => match since(checkout, base, &look)? {
            Ok(diff) => diff,
            Err(failure) => return Some(Err(failure)),
        },
        None => crate::git::command::diff(checkout, &look, given("staged"), given("untracked"))?,
    };
    let patch = diff["patch"].as_str().unwrap_or_default();
    let text = if patch.is_empty() {
        "no changes"
    } else {
        patch
    };
    Some(Ok(say_data(call.json, &diff, text)))
}

/// Everything `checkout` holds since it left `base`.
fn since(checkout: Value, base: &str, look: &Look) -> Option<Result<Value, Failure>> {
    let read = crate::git::branch_diff::read(checkout["path"].as_str()?, base, look)?;
    Some(match read {
        Ok(diff) => Ok(json!({
            "checkout": checkout,
            "staged": false,
            "base": base,
            "mergeBase": diff.merge_base,
            "ahead": diff.ahead as u64,
            "omitted": diff.omitted,
            "rows": crate::git::command::diff_rows(&diff.patch)?,
            "patch": diff.patch,
        })),
        Err(Refusal::Usage(why)) => Err(Failure::usage(why)),
        Err(Refusal::Failed(failed)) => Err(failed.into()),
    })
}
