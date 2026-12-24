//! `mesa prs diff` (prs/service.ts `diff` over github-diff.ts and bitbucket-diff.ts): one pull
//! request's changes, base to head, as one patch, and the rows the diff views draw. The phone's
//! PR changes read it here too.

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::reach::{Reached, unwrap};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let number = crate::prs::reach::number(call.one("number")?);
    let patch =
        crate::prs::reach::reach(call, call.one("project")?)?.and_then(|at| patch(&at, number));
    let patch = match patch {
        Ok(patch) => patch,
        Err(failure) => return Some(failure.answer(json)),
    };
    // The rows carry the patch already; --json leaves the raw text out, as mesa diff does.
    let data = json!({"rows": crate::git::command::diff_rows(&patch)?});
    let text = if patch.is_empty() {
        "No changes."
    } else {
        patch.as_str()
    };
    Some(say_data(json, &data, text))
}

/// The PR's patch: `gh pr diff` (GitHub refuses one past its own limits, a failed read), or twg's
/// `content`.
pub fn patch(at: &Reached, number: f64) -> Result<String, Failure> {
    let n = crate::shared::formats::js_json::number_text(number.trunc());
    let read = if at.provider == "github" {
        let args = [
            "pr", "diff", "--repo", &at.repo, "--color", "never", "--", &n,
        ];
        // runText: stdout as it is, else why it failed.
        match crate::code::programs::gh(&at.repo, &args, 60) {
            Some(ran) if ran.ok => Ok(ran.stdout),
            Some(ran) => {
                let detail = ran
                    .detail()
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("Command failed: gh {}", args.join(" ")));
                Err((
                    "failed",
                    Some(crate::shared::formats::schema::js_trim(&detail).to_owned()),
                ))
            }
            None => Err(("timeout", None)),
        }
    } else {
        crate::prs::reach::twg(&["bitbucket", "pull-requests", "diff", &n, "--repo", &at.repo])
            .and_then(|raw| {
                raw.get("content")
                    .and_then(|c| c.as_str())
                    .map(str::to_owned)
                    .ok_or(("invalid-data", None))
            })
    };
    unwrap(at.cli(), read)
}
