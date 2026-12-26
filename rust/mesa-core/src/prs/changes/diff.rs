//! `mesa prs diff` (prs/service.ts `diff` over github-diff.ts and bitbucket-diff.ts): one pull
//! request's changes, base to head, as one patch, and the rows the diff views draw. The phone's
//! PR changes read it here too. With `--since-review`, only what came after my last review (since/).

use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::reach::Reached;
use crate::prs::reach::failure::unwrap;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let number = crate::prs::reach::number(call.one("number")?);
    let since = call.values.given("since-review");
    let read = crate::prs::reach::reach(call, call.one("project")?)?.and_then(|at| {
        if since {
            let since = crate::prs::changes::since::read(call, &at, number)?;
            return Ok((since.patch, Some((since.said, since.words))));
        }
        Ok((patch(&at, number)?, None))
    });
    let (patch, since) = match read {
        Ok(read) => read,
        Err(failure) => return Some(failure.answer(json)),
    };
    // The rows carry the patch already; --json leaves the raw text out, as mesa diff does.
    let mut data = json!({"rows": crate::git::command::diff_rows(&patch)?});
    let mut text = if patch.is_empty() {
        "No changes.".to_owned()
    } else {
        patch
    };
    if let Some((said, words)) = since {
        data["since"] = said;
        text = format!("{words}\n\n{text}");
    }
    Some(say_data(json, &data, &text))
}

/// The PR's patch: `gh pr diff` (GitHub refuses one past its own limits, a failed read), or twg's
/// `content`.
pub fn patch(at: &Reached, number: f64) -> Result<String, Failure> {
    let n = crate::shared::formats::js_json::number_text(number.trunc());
    let read = if at.provider == "github" {
        let args = [
            "pr", "diff", "--repo", &at.repo, "--color", "never", "--", &n,
        ];
        crate::code::programs::gh(&at.repo, &args, 60)
            .ok_or(("timeout", None))
            .and_then(crate::prs::reach::failure::stdout_of)
    } else {
        crate::prs::reach::bitbucket::twg(&[
            "bitbucket",
            "pull-requests",
            "diff",
            &n,
            "--repo",
            &at.repo,
        ])
        .and_then(|raw| {
            raw.get("content")
                .and_then(|c| c.as_str())
                .map(str::to_owned)
                .ok_or(("invalid-data", None))
        })
    };
    unwrap(at.cli(), read)
}
