//! `mesa prs publish` and `prs verdict` (prs/review.ts `publish`, `verdict`): from a live
//! review session of the pull request, my pending drafts posted as comments (never an approval,
//! ADR-0024; a connection receipt), or a verdict on an earlier thread of mine kept for the
//! session's round in the profile's `prs/<project>/<number>.json`.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::drafts::DraftInput;
use crate::prs::list::Failure as ReadFailure;
use crate::prs::reach::{gh_graphql, unwrap};

/// verdicts.ts VERDICT_STATES.
const VERDICT_STATES: [&str; 3] = ["addressed", "partly", "not"];

/// github-publish.ts SUBMIT: the event a literal, so it can only ever comment.
const SUBMIT: &str = "mutation($review: ID!) {
  submitPullRequestReview(input: {pullRequestReviewId: $review, event: COMMENT}) {
    pullRequestReview { id }
  }
}";

pub fn publish(call: &Call) -> Option<ExitCode> {
    Some(published(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn published(call: &Call) -> Result<ExitCode, Failure> {
    let (project, number) = target(call)?;
    let n = crate::shared::formats::js_json::number_text(number);
    let review = review_caller(
        call,
        &project,
        number,
        Some("post"),
        &format!(
            "publishing #{n} needs a live review session of it in {project} started to post its comments; submit drafts on the provider instead"
        ),
    )?;
    let at = crate::prs::reach::reach(call, &project)
        .unwrap_or_else(|| Err(Failure::internal("the project's remote does not read")))?;
    let read = if at.provider == "github" {
        publish_github(&at.repo, number)
    } else {
        publish_bitbucket(&at.repo, number)
    };
    let count = unwrap(at.cli(), read)?;
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "connection",
        summary: format!("Published {count} review comments on {project} #{n}"),
        project: Some(project.clone()),
        inputs: json!({"project": project, "number": crate::shared::formats::js_json::number(number), "round": review["round"]}),
        outputs: json!({"provider": at.provider, "published": count}),
        ..Default::default()
    };
    let kept = crate::receipts::write::record(call, action)
        .ok_or_else(|| Failure::internal("the receipt could not be written"))?;
    Ok(crate::receipts::write::recorded(
        call.json,
        json!({"published": count}),
        &format!("Published {count} comments on #{n}"),
        kept,
    ))
}

pub fn verdict(call: &Call) -> Option<ExitCode> {
    Some(verdicted(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn verdicted(call: &Call) -> Result<ExitCode, Failure> {
    let (project, number) = target(call)?;
    let n = crate::shared::formats::js_json::number_text(number);
    let review = review_caller(
        call,
        &project,
        number,
        None,
        &format!("a verdict on #{n} comes from a live review session of it in {project}"),
    )?;
    let thread = call.values.value("thread").unwrap_or_default();
    let state = call.values.value("state").unwrap_or_default();
    let note = call.values.value("note").filter(|n| !n.is_empty());
    // decimal(--confidence): a number, else the CLI's usage error.
    let confidence = match call.values.value("confidence").filter(|c| !c.is_empty()) {
        Some(c) => {
            let parsed = crate::shared::formats::schema::js_trim(c)
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite());
            Some(parsed.ok_or_else(|| {
                Failure::new("usage", format!("--confidence must be a number, not {c}"))
            })?)
        }
        None => None,
    };
    if !VERDICT_STATES.contains(&state) {
        let message = format!("--state is one of {}", VERDICT_STATES.join(", "));
        return Err(Failure::new("usage", message));
    }
    if confidence.is_some_and(|c| !(0.0..=1.0).contains(&c)) {
        return Err(Failure::new(
            "usage",
            "--confidence is a number from 0 to 1",
        ));
    }
    if thread.is_empty() {
        return Err(Failure::new("invalid_config", "thread: must not be empty"));
    }
    let mut verdict = Map::new();
    verdict.insert("thread".into(), json!(thread));
    verdict.insert("state".into(), json!(state));
    if let Some(note) = note {
        verdict.insert("note".into(), json!(note));
    }
    if let Some(c) = confidence {
        verdict.insert(
            "confidence".into(),
            crate::shared::formats::js_json::number(c),
        );
    }
    verdict.insert("round".into(), review["round"].clone());
    verdict.insert("at".into(), json!(crate::shared::state::now_iso()));
    let dir = crate::profile::context::path_of(call, "prs");
    let file = Path::new(&dir).join(&project).join(format!("{n}.json"));
    let kept = Value::Object(verdict.clone());
    let changed = crate::shared::state::change_json::<(), ()>(&file, |current| {
        let mut list = current
            .and_then(|c| c["verdicts"].as_array().cloned())
            .unwrap_or_default();
        list.push(kept);
        crate::shared::state::Change::Next(json!({"verdicts": list}), ())
    });
    if !matches!(changed, Some(Ok(()))) {
        return Err(Failure::new(
            "invalid_config",
            format!("{}: does not read as PR comment verdicts", file.display()),
        ));
    }
    let text = format!(
        "{thread}: {state} (round {})",
        crate::shared::formats::js_json::number_text(review["round"].as_f64().unwrap_or_default())
    );
    Ok(say_data(call.json, &Value::Object(verdict), &text))
}

/// `prTarget` with its refusal said.
fn target(call: &Call) -> Result<(String, f64), Failure> {
    crate::prs::reach::target(call).unwrap_or_else(|| {
        Err(Failure::new(
            "usage",
            "pass the project: <project> <number>",
        ))
    })
}

/// `reviewCaller`: the calling session's review when it is a live review of this PR in this
/// project (and, with `mode`, started that way); refused with `why` otherwise.
fn review_caller(
    call: &Call,
    project: &str,
    number: f64,
    mode: Option<&str>,
    why: &str,
) -> Result<Value, Failure> {
    let refused = || Failure::new("usage", why);
    let dir = crate::profile::context::path_of(call, "sessions");
    let profile = crate::profile::context::name(call).ok_or_else(refused)?;
    let (session, _) =
        crate::sessions::record::store::caller(&profile, Path::new(&dir)).ok_or_else(refused)?;
    let caller = session.ok_or_else(refused)?;
    let review = caller.get("review").cloned().unwrap_or(Value::Null);
    let over = crate::sessions::start::open::is_over(&caller);
    if over
        || caller.get("project").and_then(Value::as_str) != Some(project)
        || review["pr"].as_f64() != Some(number)
        || mode.is_some_and(|m| review["mode"] != m)
    {
        return Err(refused());
    }
    Ok(review)
}

/// `publishGithub`: my pending review, its summary and comments, submitted as one COMMENT review.
fn publish_github(repo: &str, number: f64) -> Result<f64, ReadFailure> {
    let (_, pending) = crate::prs::drafts::pending_of(repo, number)?;
    let Some(pending) = pending else {
        return Ok(0.0);
    };
    let id = pending["id"].as_str().ok_or(("invalid-data", None))?;
    let raw = gh_graphql(repo, SUBMIT, &[("review", id)], &[])?;
    raw.pointer("/data/submitPullRequestReview/pullRequestReview/id")
        .and_then(Value::as_str)
        .ok_or(("invalid-data", None))?;
    let comments = pending["comments"]["nodes"].as_array().map_or(0, Vec::len);
    let body = pending["body"].as_str().unwrap_or_default();
    let summary = usize::from(!crate::shared::formats::schema::js_trim(body).is_empty());
    Ok((comments + summary) as f64)
}

/// `publishBitbucket`: each pending comment of mine posted again (summary, inline, then replies,
/// each after the draft it answers), and its pending copy deleted.
fn publish_bitbucket(repo: &str, number: f64) -> Result<f64, ReadFailure> {
    let read = crate::prs::show::show_bitbucket(repo, number)?;
    let drafts: Vec<Value> = read
        .detail
        .get("drafts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let drafts = posting_order(drafts);
    let mut posted_as: Map<String, Value> = Map::new();
    let mut published = 0usize;
    let total = drafts.len();
    let stopped = |published: usize, step: String, (code, detail): ReadFailure| -> ReadFailure {
        let detail = match detail {
            Some(d) if !d.is_empty() => {
                format!("{published} of {total} drafts posted; {step} failed: {d}")
            }
            _ => format!("{published} of {total} drafts posted; {step} failed"),
        };
        (code, Some(detail))
    };
    for d in &drafts {
        let id = d["id"].as_str().unwrap_or_default();
        let reply = d["replyTo"].as_str().map(|r| {
            posted_as
                .get(r)
                .and_then(Value::as_str)
                .unwrap_or(r)
                .to_owned()
        });
        let input = DraftInput {
            text: d["body"].as_str().unwrap_or_default(),
            path: if reply.is_some() {
                None
            } else {
                d["path"].as_str()
            },
            line: if reply.is_some() {
                None
            } else {
                d["line"].as_f64()
            },
            reply_to: reply.as_deref(),
        };
        let made = crate::prs::drafts::create_comment(repo, number, &input, false)
            .map_err(|f| stopped(published, format!("posting draft {id}"), f))?;
        published += 1;
        posted_as.insert(id.to_owned(), made["id"].clone());
        crate::prs::drafts::delete_comment(repo, number, id)
            .map_err(|f| stopped(published, format!("deleting the pending copy of {id}"), f))?;
    }
    Ok(published as f64)
}

/// `postingOrder`: the summary, then inline comments, then replies, deeper ones later.
fn posting_order(drafts: Vec<Value>) -> Vec<Value> {
    let by_id: Map<String, Value> = drafts
        .iter()
        .filter_map(|d| Some((d["id"].as_str()?.to_owned(), d.clone())))
        .collect();
    let depth = |d: &Value| {
        let mut n = 0;
        let mut up = d["replyTo"].as_str().and_then(|r| by_id.get(r));
        while let Some(u) = up {
            if n >= 100 {
                break;
            }
            n += 1;
            up = u["replyTo"].as_str().and_then(|r| by_id.get(r));
        }
        n
    };
    let rank = |d: &Value| {
        if d["replyTo"].as_str().is_some() {
            2 + depth(d)
        } else if d["path"].is_null() {
            0
        } else {
            1
        }
    };
    let mut sorted = drafts.clone();
    sorted.sort_by_key(rank);
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_goes_first_then_inline_then_replies_after_what_they_answer() {
        let drafts = vec![
            json!({"id": "3", "path": "a", "replyTo": "2"}),
            json!({"id": "2", "path": "a", "line": 1}),
            json!({"id": "4", "path": null, "replyTo": "3"}),
            json!({"id": "1", "path": null}),
        ];
        let ids: Vec<String> = posting_order(drafts)
            .iter()
            .map(|d| d["id"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(ids, ["1", "2", "3", "4"]);
    }
}
