//! `mesa prs discard` (prs/service.ts `discard`): one of my Pending drafts deleted, kept as a
//! connection receipt, or a finding held back dropped from Mesa. A finish takes back an undecided
//! finding's pending copy the same way.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::drafts::findings::{Findings, Stand};
use crate::prs::drafts::{DELETE_EMPTY, SUMMARY, at, own_github};
use crate::prs::list::Failure as ReadFailure;
use crate::prs::reach::{Reached, gh_graphql, twg, unwrap};
use crate::prs::show::SUMMARY_PREFIX;

const DELETE_COMMENT: &str = "mutation($id: ID!) {
  deletePullRequestReviewComment(input: {id: $id}) { clientMutationId }
}";

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(discarded(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn discarded(call: &Call) -> Result<ExitCode, Failure> {
    let (project, id) = (call.arg("project"), call.arg("id"));
    let number = crate::prs::reach::number(call.arg("number"));
    let at = crate::prs::reach::reached(call, project)?;
    let mut findings = Findings::open(call, project, number)?;
    let take_back = |left: &str| unwrap(at.cli(), take_back(&at, number, id, left));
    match findings.stand(&at, number, id)? {
        Stand::Mine => take_back("")?,
        Stand::Pending(rows, left) => {
            take_back(&left)?;
            findings.decide(&rows, None)?;
        }
        Stand::Held(rows) => {
            crate::prs::reach::by_a_person("Discarding a finding that is held back")?;
            findings.decide(&rows, None)?;
        }
    }
    let n = crate::shared::formats::js_json::number_text(number);
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "connection",
        summary: format!("Discarded a pending comment on {project} #{n}"),
        project: Some(project.to_owned()),
        inputs: json!({"project": project, "number": crate::shared::formats::js_json::number(number), "id": id}),
        outputs: json!({"provider": at.provider, "id": id}),
        ..Default::default()
    };
    Ok(crate::receipts::write::recorded(
        call.json,
        json!({"id": id}),
        &format!("Discarded {id}"),
        crate::receipts::write::record_or_warn(call, action),
    ))
}

/// My Pending draft `id` off the provider; a GitHub summary keeps the words `left` of it.
pub(crate) fn take_back(
    reached: &Reached,
    number: f64,
    id: &str,
    left: &str,
) -> Result<(), ReadFailure> {
    if reached.provider == "github" {
        discard_github(&reached.repo, number, id, left)
    } else {
        discard_bitbucket(&reached.repo, number, id)
    }
}

/// `discardGithub`: only a draft of mine on this PR; a comment deleted, or the summary cut to what
/// is `left` of it (the review removed when nothing is in it).
fn discard_github(repo: &str, number: f64, id: &str, left: &str) -> Result<(), ReadFailure> {
    own_github(repo, number, id)?;
    let Some(review) = id.strip_prefix(SUMMARY_PREFIX) else {
        let raw = gh_graphql(repo, DELETE_COMMENT, &[("id", id)], &[])?;
        at(&raw, &["deletePullRequestReviewComment"])?
            .as_object()
            .ok_or(("invalid-data", None))?;
        return Ok(());
    };
    let raw = gh_graphql(repo, SUMMARY, &[("review", review), ("body", left)], &[])?;
    let comments = at(
        &raw,
        &[
            "updatePullRequestReview",
            "pullRequestReview",
            "comments",
            "totalCount",
        ],
    )?;
    if left.is_empty() && comments.as_f64() == Some(0.0) {
        let raw = gh_graphql(repo, DELETE_EMPTY, &[("review", review)], &[])?;
        raw.get("data")
            .and_then(|d| d.get("deletePullRequestReview"))
            .ok_or(("invalid-data", None))?;
    }
    Ok(())
}

/// `discardBitbucket`: the comment deleted once it reads still pending; a posted one stays.
fn discard_bitbucket(repo: &str, number: f64, id: &str) -> Result<(), ReadFailure> {
    let n = crate::shared::formats::js_json::number_text(number);
    let (comment, repo_flag) = (format!("--comment={id}"), format!("--repo={repo}"));
    let found = twg(&[
        "bitbucket",
        "pull-requests",
        "comment",
        "get",
        &n,
        &comment,
        &repo_flag,
    ])?;
    match found.get("pending").and_then(Value::as_bool) {
        None => return Err(("invalid-data", None)),
        Some(false) => return Err(("failed", Some("not a pending draft".into()))),
        Some(true) => {}
    }
    delete_comment(repo, number, id)
}

/// bitbucket-drafts.ts `deleteComment`: the comment deleted.
pub(crate) fn delete_comment(repo: &str, number: f64, id: &str) -> Result<(), ReadFailure> {
    let n = crate::shared::formats::js_json::number_text(number);
    let (pr, comment, repo_flag) = (
        format!("--pull-request={n}"),
        format!("--comment={id}"),
        format!("--repo={repo}"),
    );
    let gone = twg(&[
        "bitbucket",
        "pull-requests",
        "comment",
        "delete",
        &pr,
        &comment,
        &repo_flag,
        "--yes",
    ])?;
    if gone.get("deleted") != Some(&Value::Bool(true)) {
        return Err(("invalid-data", None));
    }
    Ok(())
}
