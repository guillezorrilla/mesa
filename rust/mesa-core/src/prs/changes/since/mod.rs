//! `mesa prs diff --since-review`: only what a pull request's author changed since I last reviewed it,
//! and every change, saying why, when that cannot be told.

mod compare;
pub mod reviewed;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::reach::Reached;
use crate::shared::formats::js_json::number_text;

/// A patch, what `--json` says of it (null when I never reviewed), and the same in words.
pub struct Since {
    pub patch: String,
    pub said: Value,
    pub words: String,
}

pub fn read(call: &Call, at: &Reached, number: f64) -> Result<Since, Failure> {
    let (pr, head_ref) = crate::prs::show::read_with(call, at, number)?;
    let whole = |said: Value, why: String| {
        Ok(Since {
            patch: crate::prs::changes::diff::patch(at, number)?,
            said,
            words: format!("{why} These are all its changes."),
        })
    };
    let n = number_text(number);
    if pr["reviewed"].is_null() {
        return whole(
            Value::Null,
            format!("Mesa knows of no review of yours on #{n}."),
        );
    }
    let commit = &pr["reviewed"]["commit"];
    let since = commit
        .as_str()
        .map(|commit| compare::since(at, &pr, &head_ref, commit));
    match since {
        Some(Ok(Some((patch, commits)))) => {
            let counted = crate::impact::report::counted(commits as usize, "commit");
            Ok(Since {
                patch,
                said: json!({"commit": commit, "gone": false, "commits": commits}),
                words: format!("{counted} pushed since your review of #{n}."),
            })
        }
        None | Some(Ok(None)) => whole(
            json!({"commit": commit, "gone": true, "commits": null}),
            "The commit you reviewed is gone.".to_owned(),
        ),
        // The provider still gives the whole diff to one whose git cannot reach it.
        Some(Err(failure)) => {
            let said = json!({"commit": commit, "gone": false, "commits": null, "problem": failure.message});
            whole(said, format!("{}.", failure.message))
        }
    }
}
