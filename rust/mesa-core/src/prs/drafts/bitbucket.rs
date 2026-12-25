//! My Pending drafts on Bitbucket: comments of mine that `twg` keeps pending.

use serde_json::Value;

use crate::prs::drafts::input::DraftInput;
use crate::prs::drafts::refused::not_taken;
use crate::prs::reach::bitbucket::twg;
use crate::prs::reach::failure::ReadFailure;

/// `draftBitbucket`: one comment, `--pending`; values as `--flag=value`, so a body or path
/// starting with `-` stays a value.
pub(crate) fn draft_bitbucket(
    repo: &str,
    number: f64,
    input: &DraftInput,
) -> Result<Value, ReadFailure> {
    create_comment(repo, number, input, true)
        .map_err(|failure| not_taken("Bitbucket", input, failure))
}

/// My pending drafts on a Bitbucket pull request, as `mesa prs show` gives them.
pub(crate) fn drafts_bitbucket(repo: &str, number: f64) -> Result<Vec<Value>, ReadFailure> {
    Ok(crate::prs::show::bitbucket::show_bitbucket(repo, number)?.drafts())
}

/// bitbucket-drafts.ts `createComment`: one comment, pending or posted.
pub(crate) fn create_comment(
    repo: &str,
    number: f64,
    input: &DraftInput,
    pending: bool,
) -> Result<Value, ReadFailure> {
    let n = crate::shared::formats::js_json::number_text(number);
    let mut args = vec![
        "bitbucket".to_owned(),
        "pull-requests".into(),
        "comment".into(),
        "create".into(),
        format!("--pull-request={n}"),
        format!("--repo={repo}"),
        format!("--text={}", input.text),
    ];
    if pending {
        args.push("--pending".into());
    }
    if let Some(to) = input.reply_to {
        args.push(format!("--reply-to={to}"));
    } else if let Some(path) = input.path {
        args.push(format!("--path={path}"));
        let n = crate::shared::formats::js_json::number_text;
        args.extend(match (input.line, input.from, input.old) {
            (None, ..) => vec![],
            (Some(line), None, false) => vec![format!("--line={}", n(line))],
            (Some(line), None, true) => vec![format!("--from-line={}", n(line))],
            (Some(line), Some(from), false) => vec![
                format!("--start-line={}", n(from)),
                format!("--end-line={}", n(line)),
            ],
            (Some(line), Some(from), true) => vec![
                format!("--start-from-line={}", n(from)),
                format!("--end-from-line={}", n(line)),
            ],
        });
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let made = twg(&args)?;
    crate::prs::show::bitbucket::draft_of(&made).ok_or(("invalid-data", None))
}

/// A pending copy with the new words, then the old one deleted; the copy's id. twg can change a
/// comment in place but does not say that a pending one stays pending, so Mesa never asks it to.
pub(crate) fn edit_bitbucket(
    repo: &str,
    number: f64,
    id: &str,
    text: &str,
) -> Result<String, ReadFailure> {
    let drafts = drafts_bitbucket(repo, number)?;
    let old = drafts.iter().find(|d| d["id"] == id);
    let old = old.ok_or_else(|| crate::prs::drafts::refused::not_mine(id, number))?;
    if let Some(reply) = drafts.iter().find(|d| d["replyTo"] == id) {
        let reply = reply["id"].as_str().unwrap_or_default();
        let message = format!(
            "your draft {reply} answers {id}, which Bitbucket can only replace: discard {reply} first"
        );
        return Err(("refused", Some(message)));
    }
    let input = DraftInput::again(old, text, old["replyTo"].as_str());
    let made = create_comment(repo, number, &input, true)?;
    let new = made["id"].as_str().ok_or(("invalid-data", None))?;
    delete_comment(repo, number, id).map_err(|(reason, detail)| {
        let why = detail.map(|d| format!(": {d}")).unwrap_or_default();
        let left = format!("{new} has the new words, but {id} was not deleted, discard it{why}");
        (reason, Some(left))
    })?;
    Ok(new.to_owned())
}

/// `discardBitbucket`: the comment deleted once it reads still pending; a posted one stays.
pub(crate) fn discard_bitbucket(repo: &str, number: f64, id: &str) -> Result<(), ReadFailure> {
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
