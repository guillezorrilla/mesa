//! The commit of a pull request I last reviewed: as its provider's own review has it, else as my finish
//! or a review session recorded it in Mesa. An answer in a thread is not a review: what was pushed before it may
//! not have been read.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::bitbucket::user;
use crate::prs::list::{last_word, login, nodes};
use crate::prs::reach::Reached;
use crate::prs::show::PrRead;
use crate::shared::formats::js_json::{number_text, pretty};
use crate::shared::formats::schema::{iso_offset_ms, js_trim};
use crate::shared::state;

#[derive(Clone)]
pub struct Reviewed {
    /// None when the provider no longer has it.
    pub commit: Option<String>,
}

impl Reviewed {
    /// As `mesa prs show` gives it, with whether the `head` of an open one is another commit: a next
    /// round. Bitbucket shortens its hashes.
    pub fn json(&self, head: Option<&str>) -> Value {
        let same = |head: &str| {
            let commit = self.commit.as_deref();
            commit.is_some_and(|c| c.starts_with(head) || head.starts_with(c))
        };
        json!({"commit": self.commit, "moved": head.is_some_and(|head| !same(head))})
    }
}

/// The one of `read`: the provider's when it still names a commit, else Mesa's.
pub fn last(call: &Call, at: &Reached, number: f64, read: &PrRead) -> Option<Reviewed> {
    let finish = by_finish(call, &at.project, number);
    let sent = finish.as_ref().map_or(i64::MIN, |(sent, _)| *sent);
    let provided = match at.provider {
        "github" => read.reviewed.clone(),
        // A later finish of text alone is no review there, so an older one is not the last.
        _ => on_bitbucket(&at.repo, number, read)
            .filter(|(reviewed, _)| *reviewed >= sent)
            .map(|(_, reviewed)| reviewed),
    };
    if provided.as_ref().is_some_and(|r| r.commit.is_some()) {
        return provided;
    }
    finish
        .map(|(_, reviewed)| reviewed)
        .or_else(|| by_session(call, &at.project, number, read))
        .or(provided)
}

fn finish_file(call: &Call, project: &str, number: f64) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "prs"))
        .join(project)
        .join(format!("{}.reviewed.json", number_text(number)))
}

/// Keeps `head` as what I reviewed when I finished: a Bitbucket review of text alone leaves no trace of
/// it there. The caller holds the pull request's findings, whose folder it is in.
pub fn finished(call: &Call, project: &str, number: f64, head: &str) -> Result<(), Failure> {
    let text = pretty(&json!({"head": head, "at": state::now_iso()}));
    let file = finish_file(call, project, number);
    state::written(&file, format!("{text}\n").as_bytes(), 0o600)
}

/// When I last finished, and on what.
fn by_finish(call: &Call, project: &str, number: f64) -> Option<(i64, Reviewed)> {
    let kept = state::read_json(&finish_file(call, project, number)).flatten()?;
    let commit = Some(kept["head"].as_str()?.to_owned());
    let at = kept["at"].as_str().and_then(iso_offset_ms);
    Some((at.unwrap_or_default(), Reviewed { commit }))
}

/// From a GitHub pull request's reviews, oldest first.
pub fn on_github(reviews: &[Value], me: &str) -> Option<Reviewed> {
    let review = reviews.iter().rev().find(|r| {
        login(r, "author").as_deref() == Some(me) && r["state"] != "PENDING" && !only_answers(r)
    })?;
    let commit = review["commit"]["oid"].as_str().map(str::to_owned);
    Some(Reviewed { commit })
}

/// GitHub keeps an answer in a thread as a review of its own.
fn only_answers(review: &Value) -> bool {
    let comments = nodes(&review["comments"]).into_iter().flatten();
    review["state"] == "COMMENTED"
        && js_trim(review["body"].as_str().unwrap_or_default()).is_empty()
        && comments.into_iter().all(|c| c["replyTo"].is_object())
}

/// On Bitbucket no review names its commit, but the pull request's activity says which one was its
/// head at the time: my approval, change request or comment in the changes, as one in the conversation
/// ("will look tomorrow") is no review. None when I wrote nothing on it, or the activity does not say.
/// shortcut: the newest 100 events; page through them when a review is further back.
fn on_bitbucket(repo: &str, number: f64, read: &PrRead) -> Option<(i64, Reviewed)> {
    last_word(&read.pr, &read.me)?;
    let n = number_text(number);
    let activity = [
        "bitbucket",
        "pull-requests",
        "activity",
        &n,
        "--limit",
        "100",
    ];
    let events = crate::prs::reach::twg(&[&activity[..], &["--repo", repo]].concat()).ok()?;
    head_at_review(events.as_array()?, &read.me)
}

fn head_at_review(events: &[Value], me: &str) -> Option<(i64, Reviewed)> {
    let mine = |by: &Value| user(&by["user"]).as_deref() == Some(me);
    let ms = |at: &Value| at.as_str().and_then(iso_offset_ms);
    let reviewed = events.iter().filter_map(|event| {
        let decided = [&event["approval"], &event["changes_requested"]];
        if let Some(decided) = decided.into_iter().find(|d| mine(d)) {
            return ms(&decided["date"]);
        }
        let said = &event["comment"];
        let review = mine(said)
            && said["inline"].is_object()
            && said["parent"].is_null()
            && said["pending"] != true;
        review.then(|| ms(&said["created_on"])).flatten()
    });
    let reviewed = reviewed.max()?;
    let heads = events.iter().filter_map(|event| {
        let update = &event["update"];
        let commit = update["source"]["commit"]["hash"].as_str()?;
        Some((ms(&update["date"])?, commit))
    });
    let (_, commit) = heads
        .filter(|(at, _)| *at <= reviewed)
        .max_by_key(|(at, _)| *at)?;
    let commit = Some(commit.to_owned());
    Some((reviewed, Reviewed { commit }))
}

/// The head of the newest round Mesa ran that is through. One that began after my last word on the pull
/// request has not been sent yet, so it is not what I last reviewed. Without a word of mine it has to
/// have ended well: one that failed at its start read nothing.
fn by_session(call: &Call, project: &str, number: f64, read: &PrRead) -> Option<Reviewed> {
    let last = last_word(&read.pr, &read.me);
    let (rounds, _) = crate::prs::review_start::reviews_of(call, project, number)?;
    let counts = |round: &serde_json::Map<String, Value>| match last {
        Some(last) => {
            let began = round.get("startedAt").and_then(Value::as_str);
            began
                .and_then(iso_offset_ms)
                .is_some_and(|began| began <= last)
        }
        None => matches!(round["lastState"]["state"].as_str(), Some("idle" | "done")),
    };
    let round = rounds
        .iter()
        .rev()
        .find(|r| !crate::prs::review_start::in_progress(r) && counts(r))?;
    let commit = round["review"]["head"].as_str()?.to_owned();
    Some(Reviewed {
        commit: Some(commit),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_on_github_is_no_review() {
        let review = |state: &str, oid: &str, comments: Value| {
            json!({"author": {"login": "me"}, "state": state, "body": "",
                "commit": {"oid": oid}, "comments": {"nodes": comments}})
        };
        let mut reviews = vec![
            review("COMMENTED", "a", json!([{"replyTo": null}])),
            review("COMMENTED", "b", json!([{"replyTo": {"id": "c1"}}])),
            review("PENDING", "c", json!([{"replyTo": null}])),
        ];
        let commit = |reviews: &[Value]| on_github(reviews, "me").and_then(|r| r.commit);
        assert_eq!(commit(&reviews).as_deref(), Some("a"));
        reviews.push(review("APPROVED", "d", json!([])));
        assert_eq!(commit(&reviews).as_deref(), Some("d"));
        assert!(on_github(&reviews, "ann").is_none());
    }

    #[test]
    fn a_short_hash_is_the_same_commit() {
        let reviewed = Reviewed {
            commit: Some("45739a920b89".into()),
        };
        assert_eq!(reviewed.json(Some("45739a920b89aa"))["moved"], false);
        assert_eq!(reviewed.json(Some("0271240feadd"))["moved"], true);
        assert_eq!(reviewed.json(None)["moved"], false);
    }
}
