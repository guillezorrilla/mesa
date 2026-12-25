//! `mesa prs draft` and `prs discard` (prs/service.ts `draft`, `discard` over github-draft.ts and
//! bitbucket-drafts.ts): one Pending draft left on a pull request (inline, a reply, or the review
//! summary), or one of mine deleted, each kept as a connection receipt. No one sees a draft until I
//! submit the review on the provider; nothing here posts, approves or submits (ADR-0024). The
//! phone's reply reads the draft command.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::prs::list::Failure as ReadFailure;
use crate::prs::reach::{Reached, gh_graphql, repo_vars, twg, unwrap};
use crate::prs::show::{SUMMARY_PREFIX, place};

/// DRAFT_BAR: the least score a ranked finding needs to become a draft.
pub const DRAFT_BAR: f64 = 7.0;

const PENDING: &str = "query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      id
      pending: reviews(states: PENDING, first: 1) {
        nodes { id body comments(first: 100) { nodes { id } } }
      }
    }
  }
}";
const START: &str = "mutation($pr: ID!, $body: String) {
  addPullRequestReview(input: {pullRequestId: $pr, body: $body}) { pullRequestReview { id body } }
}";
const INLINE: &str = "mutation($review: ID!, $path: String!, $line: Int!, $side: DiffSide!, $startLine: Int, $startSide: DiffSide, $body: String!) {
  addPullRequestReviewThread(input: {pullRequestReviewId: $review, path: $path, line: $line, side: $side, startLine: $startLine, startSide: $startSide, body: $body}) {
    thread { comments(first: 1) { nodes { id path line body } } }
  }
}";
const REPLY: &str = "mutation($review: ID!, $thread: ID!, $body: String!) {
  addPullRequestReviewThreadReply(input: {pullRequestReviewId: $review, pullRequestReviewThreadId: $thread, body: $body}) {
    comment { id path line body }
  }
}";
pub(crate) const SUMMARY: &str = "mutation($review: ID!, $body: String!) {
  updatePullRequestReview(input: {pullRequestReviewId: $review, body: $body}) {
    pullRequestReview { id body comments { totalCount } }
  }
}";
const DELETE_COMMENT: &str = "mutation($id: ID!) {
  deletePullRequestReviewComment(input: {id: $id}) { clientMutationId }
}";
const DELETE_EMPTY: &str = "mutation($review: ID!) {
  deletePullRequestReview(input: {pullRequestReviewId: $review}) { pullRequestReview { id } }
}";

/// A draft to leave (reader.ts `DraftInput`).
#[derive(Default)]
pub struct DraftInput<'a> {
    pub text: &'a str,
    pub path: Option<&'a str>,
    /// The line, or the last one of a range.
    pub line: Option<f64>,
    /// The first line of a range.
    pub from: Option<f64>,
    /// Whether the lines are of the old version.
    pub old: bool,
    pub reply_to: Option<&'a str>,
}

impl<'a> DraftInput<'a> {
    /// The draft `d` left again with `text`; a reply sits where its thread does.
    pub(crate) fn again(d: &'a Value, text: &'a str, reply_to: Option<&'a str>) -> Self {
        let place = if reply_to.is_some() { &Value::Null } else { d };
        Self {
            text,
            path: place["path"].as_str(),
            line: place["line"].as_f64(),
            from: place["from"].as_f64(),
            old: place["side"] == "old",
            reply_to,
        }
    }

    fn side(&self) -> &'static str {
        if self.old { "old" } else { "new" }
    }

    /// Where it goes, as people read it.
    fn place(&self) -> String {
        place(
            &json!({"path": self.path, "line": self.line, "from": self.from, "side": self.side()}),
        )
    }
}

pub fn draft(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let (project, number) = match crate::prs::reach::target(call)? {
        Ok(target) => target,
        Err(failure) => return Some(failure.answer(json)),
    };
    let whole = |flag: &str| -> Option<Result<Option<f64>, ExitCode>> {
        let Some(v) = call.values.value(flag).filter(|v| !v.is_empty()) else {
            return Some(Ok(None));
        };
        if !crate::cli::checks::whole_number(v) {
            return Some(Err(usage_error(
                json,
                &format!("--{flag} must be a whole number, not {v}"),
            )));
        }
        Some(Ok(Some(crate::prs::reach::number(v))))
    };
    let line = match whole("line")? {
        Ok(line) => line,
        Err(code) => return Some(code),
    };
    let from = match whole("from")? {
        Ok(from) => from,
        Err(code) => return Some(code),
    };
    let side = call.values.value("side").unwrap_or_default();
    if !["", "new", "old"].contains(&side) {
        return Some(usage_error(
            json,
            &format!("--side must be new or old, not {side}"),
        ));
    }
    let score = match whole("score")? {
        Ok(score) => score,
        Err(code) => return Some(code),
    };
    let input = DraftInput {
        text: call.values.value("text")?,
        path: call.values.value("path").filter(|p| !p.is_empty()),
        line,
        from,
        old: side == "old",
        reply_to: call.values.value("reply-to").filter(|r| !r.is_empty()),
    };
    if let Err(failure) = check(&input, score) {
        return Some(failure.answer(json));
    }
    if let Some(score) = score.filter(|s| *s < DRAFT_BAR) {
        let data = json!({"drafted": false, "score": score as i64, "bar": DRAFT_BAR as i64});
        let text = format!("Not drafted: scored {}, under the bar of 7", score as i64);
        return Some(say_data(json, &data, &text));
    }
    let at = match crate::prs::reach::reach(call, &project)? {
        Ok(at) => at,
        Err(failure) => return Some(failure.answer(json)),
    };
    let d = match leave(&at, number, &input) {
        Ok(d) => d,
        Err(failure) => return Some(failure.answer(json)),
    };
    let n = crate::shared::formats::js_json::number(number);
    let mut inputs = Map::new();
    inputs.insert("project".into(), json!(project));
    inputs.insert("number".into(), json!(n));
    if let Some(path) = input.path {
        inputs.insert("path".into(), json!(path));
        inputs.insert(
            "line".into(),
            input
                .line
                .map(crate::shared::formats::js_json::number)
                .map_or(Value::Null, |l| json!(l)),
        );
        if let Some(from) = input.from {
            inputs.insert("from".into(), crate::shared::formats::js_json::number(from));
        }
        inputs.insert("side".into(), json!(input.side()));
    }
    if let Some(to) = input.reply_to {
        inputs.insert("replyTo".into(), json!(to));
    }
    if let Some(score) = score {
        inputs.insert("score".into(), json!(score as i64));
    }
    let n_text = crate::shared::formats::js_json::number_text(number);
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "connection",
        summary: format!(
            "Drafted a pending comment on {project} #{n_text} ({})",
            place(&d)
        ),
        project: Some(project.clone()),
        inputs: Value::Object(inputs),
        outputs: json!({"provider": at.provider, "id": d["id"], "pending": true}),
        ..Default::default()
    };
    let kept = crate::receipts::write::record(call, action)?;
    let text = format!(
        "Drafted {} at {} (pending; submit it on the provider)",
        d["id"].as_str().unwrap_or_default(),
        place(&d)
    );
    Some(crate::receipts::write::recorded(json, d, &text, kept))
}

/// service.ts `draft`'s checks on the draft itself, before any provider call.
fn check(input: &DraftInput, score: Option<f64>) -> Result<(), Failure> {
    let usage = |m: &str| Err(Failure::new("usage", m));
    if crate::shared::formats::schema::js_trim(input.text).is_empty() {
        return usage("a draft needs --text");
    }
    if score.is_some_and(|s| !(1.0..=10.0).contains(&s)) {
        return usage("--score must be a whole number from 1 to 10");
    }
    if input.reply_to.is_some() && (input.path.is_some() || input.line.is_some()) {
        return usage("a reply sits in its thread: pass --reply-to or --path and --line");
    }
    if input.path.is_some() != input.line.is_some() {
        return usage("an inline draft needs both --path and --line");
    }
    if input.line.is_some_and(|l| l < 1.0) {
        return usage("--line must be a positive whole number");
    }
    if input.line.is_none() && (input.from.is_some() || input.old) {
        return usage("--from and --side go with --path and --line");
    }
    if input.from.is_some_and(|f| f < 1.0) {
        return usage("--from must be a positive whole number");
    }
    if input.from >= input.line && input.from.is_some() {
        return usage("--from is the first line of a range: pass one before --line");
    }
    Ok(())
}

/// The provider's draft: GitHub's pending review, or a pending Bitbucket comment.
fn leave(at: &Reached, number: f64, input: &DraftInput) -> Result<Value, Failure> {
    let read = if at.provider == "github" {
        draft_github(&at.repo, number, input)
    } else {
        draft_bitbucket(&at.repo, number, input)
    };
    unwrap(at.cli(), read)
}

/// Whether a CLI's failure is about the place: the provider judged the request, or names it. A
/// sign-in or network failure is not, nor is a run that said nothing (its text is the command).
/// shortcut: read from the words, as neither CLI gives a code; add a word when one is missed.
fn about_place(detail: &str) -> bool {
    const WORDS: [&str; 9] = [
        "line", "lines", "path", "diff", "inline", "hunk", "position", "400", "422",
    ];
    !detail.starts_with("Command failed")
        && detail
            .to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| WORDS.contains(&word))
}

/// A provider's refusal of the place an inline draft names, said as one; another failure as it is.
fn not_taken(provider: &str, input: &DraftInput, (reason, detail): ReadFailure) -> ReadFailure {
    let judged = match reason {
        "refused" => true,
        "failed" => detail.as_deref().is_some_and(about_place),
        _ => false,
    };
    if input.path.is_none() || !judged {
        return (reason, detail);
    }
    let place = input.place();
    let why = detail.filter(|d| !d.is_empty()).map(|d| format!(": {d}"));
    let why = why.unwrap_or_default();
    (
        "refused",
        Some(format!(
            "{provider} did not take a comment on {place}{why}; comment on lines its diff shows"
        )),
    )
}

/// A response's `data` reached by `path`, or invalid-data.
fn at<'a>(raw: &'a Value, path: &[&str]) -> Result<&'a Value, ReadFailure> {
    let mut v = raw.get("data").ok_or(("invalid-data", None))?;
    for k in path {
        v = v
            .get(*k)
            .filter(|v| !v.is_null())
            .ok_or(("invalid-data", None))?;
    }
    Ok(v)
}

fn text<'a>(v: &'a Value, k: &str) -> Result<&'a str, ReadFailure> {
    v.get(k)
        .and_then(Value::as_str)
        .ok_or(("invalid-data", None))
}

/// `pendingOf`: the PR's id and my pending review on it, if I have one (id, body, comment ids).
pub(crate) fn pending_of(repo: &str, number: f64) -> Result<(String, Option<Value>), ReadFailure> {
    let (owner, name) = repo_vars(repo);
    let raw = gh_graphql(
        repo,
        PENDING,
        &[("owner", owner), ("name", name)],
        &[("number", number)],
    )?;
    let pr = at(&raw, &["repository", "pullRequest"])?;
    let review = at(&raw, &["repository", "pullRequest", "pending", "nodes"])?
        .as_array()
        .ok_or(("invalid-data", None))?
        .first()
        .cloned();
    Ok((text(pr, "id")?.to_owned(), review))
}

/// The pending review a refused draft started goes when nothing else is in it by now, as GitHub
/// takes no summary in one started without it. Best effort: the refusal is what is said.
fn drop_started(repo: &str, number: f64) {
    let Ok((_, Some(review))) = pending_of(repo, number) else {
        return;
    };
    let empty = review["comments"]["nodes"]
        .as_array()
        .is_some_and(Vec::is_empty)
        && review["body"].as_str() == Some("");
    if let Some(id) = review["id"].as_str().filter(|_| empty) {
        let _ = gh_graphql(repo, DELETE_EMPTY, &[("review", id)], &[]);
    }
}

/// A comment as a draft (`Comment`: id, path, line, body), on one line until its range is known.
fn comment(c: &Value) -> Result<Value, ReadFailure> {
    let line = match c.get("line") {
        Some(Value::Null) => Value::Null,
        Some(l) if l.as_f64().is_some_and(|n| n.fract() == 0.0) => l.clone(),
        _ => return Err(("invalid-data", None)),
    };
    Ok(
        json!({"id": text(c, "id")?, "path": text(c, "path")?, "line": line, "from": null, "side": "new", "body": text(c, "body")?}),
    )
}

/// `summaryDraft`: my pending review's body as a draft with no place.
fn summary(review: &Value) -> Result<Value, ReadFailure> {
    Ok(
        json!({"id": format!("{SUMMARY_PREFIX}{}", text(review, "id")?), "path": null, "line": null, "from": null, "side": null, "body": text(review, "body")?}),
    )
}

/// `draftGithub`: my pending review, started (with no event, so it stays pending) when I have
/// none, a summary written first starting it; then the draft in it.
fn draft_github(repo: &str, number: f64, input: &DraftInput) -> Result<Value, ReadFailure> {
    let inline = input.path.zip(input.line);
    let is_summary = inline.is_none() && input.reply_to.is_none();
    let (pr, mine) = pending_of(repo, number)?;
    let (review, started) = match mine {
        Some(r) => (r, false),
        None => {
            let mut vars = vec![("pr", pr.as_str())];
            if is_summary {
                vars.push(("body", input.text));
            }
            let raw = gh_graphql(repo, START, &vars, &[])?;
            (
                at(&raw, &["addPullRequestReview", "pullRequestReview"])?.clone(),
                true,
            )
        }
    };
    let id = text(&review, "id")?.to_owned();
    if let Some((path, line)) = inline {
        let made = inline_github(repo, &id, path, line, input);
        if started && made.as_ref().is_err_and(|(reason, _)| *reason == "refused") {
            drop_started(repo, number);
        }
        return made;
    }
    if let Some(to) = input.reply_to {
        let raw = gh_graphql(
            repo,
            REPLY,
            &[("review", &id), ("thread", to), ("body", input.text)],
            &[],
        )?;
        let mut c = comment(at(&raw, &["addPullRequestReviewThreadReply", "comment"])?)?;
        c["replyTo"] = json!(to);
        return Ok(c);
    }
    if started {
        return summary(&review);
    }
    let body = text(&review, "body")?;
    if crate::shared::formats::schema::js_trim(body).is_empty() {
        let why = "GitHub cannot add a summary to a pending review that has none; write it when you submit on GitHub";
        return Err(("failed", Some(why.into())));
    }
    let body = format!("{body}\n\n{}", input.text);
    let raw = gh_graphql(repo, SUMMARY, &[("review", &id), ("body", &body)], &[])?;
    summary(at(&raw, &["updatePullRequestReview", "pullRequestReview"])?)
}

/// A thread begun in my pending review; GitHub answers a place it does not take with no thread.
fn inline_github(
    repo: &str,
    review: &str,
    path: &str,
    line: f64,
    input: &DraftInput,
) -> Result<Value, ReadFailure> {
    let side = if input.old { "LEFT" } else { "RIGHT" };
    let mut strings = vec![
        ("review", review),
        ("path", path),
        ("side", side),
        ("body", input.text),
    ];
    let mut ints = vec![("line", line)];
    if let Some(from) = input.from {
        strings.push(("startSide", side));
        ints.push(("startLine", from));
    }
    let raw = gh_graphql(repo, INLINE, &strings, &ints)
        .map_err(|failure| not_taken("GitHub", input, failure))?;
    let thread = at(&raw, &["addPullRequestReviewThread"])?;
    if thread["thread"].is_null() {
        return Err(not_taken("GitHub", input, ("refused", None)));
    }
    let first = thread["thread"]["comments"]["nodes"]
        .as_array()
        .and_then(|nodes| nodes.first());
    let mut d = comment(first.ok_or(("invalid-data", None))?)?;
    d["from"] = json!(input.from.map(crate::shared::formats::js_json::number));
    d["side"] = json!(input.side());
    Ok(d)
}

/// `draftBitbucket`: one comment, `--pending`; values as `--flag=value`, so a body or path
/// starting with `-` stays a value.
fn draft_bitbucket(repo: &str, number: f64, input: &DraftInput) -> Result<Value, ReadFailure> {
    create_comment(repo, number, input, true)
        .map_err(|failure| not_taken("Bitbucket", input, failure))
}

/// My pending drafts on a Bitbucket pull request, as `mesa prs show` gives them.
pub(crate) fn drafts_bitbucket(repo: &str, number: f64) -> Result<Vec<Value>, ReadFailure> {
    let read = crate::prs::show::show_bitbucket(repo, number)?;
    let drafts = read.detail.get("drafts").and_then(Value::as_array);
    Ok(drafts.cloned().unwrap_or_default())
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
    crate::prs::show::draft_of(&made).ok_or(("invalid-data", None))
}

pub fn discard(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.one("project")?;
    let number = crate::prs::reach::number(call.one("number")?);
    let id = call.one("id")?;
    let at = match crate::prs::reach::reach(call, project)? {
        Ok(at) => at,
        Err(failure) => return Some(failure.answer(json)),
    };
    let read = if at.provider == "github" {
        discard_github(&at.repo, number, id)
    } else {
        discard_bitbucket(&at.repo, number, id)
    };
    if let Err(failure) = unwrap(at.cli(), read) {
        return Some(failure.answer(json));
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
    let kept = crate::receipts::write::record(call, action)?;
    Some(crate::receipts::write::recorded(
        json,
        json!({"id": id}),
        &format!("Discarded {id}"),
        kept,
    ))
}

/// Refused: `id` is posted, another person's, or of another pull request.
pub(crate) fn not_mine(id: &str, number: f64) -> ReadFailure {
    let n = crate::shared::formats::js_json::number_text(number);
    let message = format!("{id} is not a pending draft of yours on #{n}");
    ("refused", Some(message))
}

/// Whether `id` is one of my Pending drafts on this GitHub PR: a comment, or the review summary.
pub(crate) fn own_github(repo: &str, number: f64, id: &str) -> Result<(), ReadFailure> {
    let (_, pending) = pending_of(repo, number)?;
    let review = id.strip_prefix(SUMMARY_PREFIX);
    let mine = match (&pending, review) {
        (Some(p), Some(r)) => p["id"] == r,
        (Some(p), None) => p["comments"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|c| c["id"] == id),
        (None, _) => false,
    };
    if mine {
        Ok(())
    } else {
        Err(not_mine(id, number))
    }
}

/// `discardGithub`: only a draft of mine on this PR; a comment deleted, or the summary cleared
/// (the review removed when nothing is left in it).
fn discard_github(repo: &str, number: f64, id: &str) -> Result<(), ReadFailure> {
    own_github(repo, number, id)?;
    let Some(review) = id.strip_prefix(SUMMARY_PREFIX) else {
        let raw = gh_graphql(repo, DELETE_COMMENT, &[("id", id)], &[])?;
        at(&raw, &["deletePullRequestReviewComment"])?
            .as_object()
            .ok_or(("invalid-data", None))?;
        return Ok(());
    };
    let raw = gh_graphql(repo, SUMMARY, &[("review", review), ("body", "")], &[])?;
    let left = at(
        &raw,
        &[
            "updatePullRequestReview",
            "pullRequestReview",
            "comments",
            "totalCount",
        ],
    )?;
    if left.as_f64() == Some(0.0) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_is_checked_before_any_call() {
        let input = |text, path, line, reply_to| DraftInput {
            text,
            path,
            line,
            reply_to,
            ..Default::default()
        };
        let says = |i: DraftInput| check(&i, None).err().map(|f| f.message);
        assert_eq!(
            says(input(" ", None, None, None)).as_deref(),
            Some("a draft needs --text")
        );
        assert!(
            says(input("x", Some("a"), Some(1.0), Some("t")))
                .is_some_and(|m| m.starts_with("a reply sits"))
        );
        assert!(
            says(input("x", Some("a"), None, None))
                .is_some_and(|m| m.starts_with("an inline draft"))
        );
        assert_eq!(
            says(input("x", Some("a"), Some(0.0), None)).as_deref(),
            Some("--line must be a positive whole number")
        );
        assert!(says(input("x", None, None, Some("t"))).is_none());
    }
}
