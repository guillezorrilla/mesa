//! A pull request's place in the review queue (CONTEXT.md, Review bucket): whose turn it is and why,
//! beside the facts a row of `mesa prs` shows for it.

use serde_json::{Value, json};

use crate::prs::list::pr::{Pr, last_word};
use crate::shared::formats::schema::iso_offset_ms;

pub(super) mod bitbucket;
pub mod bucket;
pub(super) mod github;

/// What only the list reads of a pull request; a fact its provider did not say is `None` or null.
#[derive(Default)]
pub struct Facts {
    pub draft: Option<bool>,
    /// It conflicts with its base.
    pub conflict: Option<bool>,
    /// `{state, failing}` of the head's checks; the state is `none` when it has no checks.
    pub checks: Value,
    /// Lines added, lines deleted, files.
    pub size: Option<[u64; 3]>,
    /// My Pending drafts.
    pub unsent: Option<u64>,
    /// Whether I may merge in its repository.
    pub may_merge: Option<bool>,
    /// Its head commit.
    pub head: Option<String>,
    /// The comments did not read, so what the threads say is not known.
    pub no_comments: bool,
    /// The commits did not read, so news since my last word may be missing.
    pub no_commits: bool,
}

/// The queue's keys of `pr`'s row, in `bucket` for `me` with `since` as its evidence.
pub fn place(pr: &Pr, me: &str, bucket: &str, since: &Value) -> Value {
    let verdict = verdict(pr, me);
    let (turn, reason) = turn(pr, bucket, since, verdict);
    let size = |at: usize| pr.facts.size.map(|s| s[at]);
    json!({"turn": turn, "reason": reason, "threads": threads(pr, me),
        "checks": pr.facts.checks, "reviewers": reviewers(pr, me), "additions": size(0),
        "deletions": size(1), "files": size(2), "draft": pr.facts.draft,
        "conflict": pr.facts.conflict, "verdict": verdict, "unsent": pr.facts.unsent,
        "mayMerge": pr.facts.may_merge, "headSha": pr.facts.head})
}

/// Whose turn it is, and the code of why. Never `ready` on a fact that is not known, but for whether I
/// may merge, which the provider then decides; nor for me when I may not.
fn turn(
    pr: &Pr,
    bucket: &str,
    since: &Value,
    verdict: Option<&'static str>,
) -> (&'static str, &'static str) {
    if pr.state != "open" {
        return ("done", pr.state);
    }
    let facts = &pr.facts;
    let (draft, conflict) = (facts.draft == Some(true), facts.conflict == Some(true));
    let known = facts.draft.is_some() && facts.conflict.is_some() && facts.unsent.is_some();
    let known = known && !facts.no_comments && !facts.no_commits;
    let passing = matches!(facts.checks["state"].as_str(), Some("passing" | "none"));
    let ready = verdict == Some("approved") && known && passing && !draft && !conflict;
    let ready = ready && facts.may_merge != Some(false);
    match bucket {
        _ if facts.unsent.is_some_and(|n| n > 0) => ("you", "unsent"),
        "updated" if since["replies"] != 0 => ("you", "replies"),
        "updated" => ("you", "updated"),
        "need" if !draft => ("you", "asked"),
        _ if ready => ("ready", "approved"),
        _ if conflict => ("waiting", "conflict"),
        _ if draft => ("waiting", "draft"),
        "other" => ("waiting", "other"),
        // My word may be a comment alone, which on GitHub is no review.
        _ => ("waiting", verdict.unwrap_or("commented")),
    }
}

/// A row's turn and reason in words.
pub fn words(row: &Value) -> String {
    let turn = match row["turn"].as_str().unwrap_or_default() {
        "you" => "Your turn",
        "ready" => "Ready to merge",
        "waiting" => "Waiting",
        _ => "Done",
    };
    let reason = match row["reason"].as_str().unwrap_or_default() {
        "unsent" => "drafts you have not sent",
        "replies" => "the author replied",
        "updated" => "new commits since your review",
        "asked" => "your review is asked for",
        "approved" => "you approved",
        "changes" => "you asked for changes",
        "commented" => "you commented",
        "conflict" => "conflicts with its base",
        "draft" => "still a draft",
        "merged" => "merged",
        "closed" => "closed",
        _ => "not for you",
    };
    format!("{turn}: {reason}")
}

/// Whether `replies` (who, and when) to a thread of mine have someone else's after `last`, my last word.
pub fn answered<'a>(
    mut replies: impl Iterator<Item = (&'a str, &'a str)>,
    me: &str,
    last: Option<i64>,
) -> bool {
    let new = |at: &str| iso_offset_ms(at).is_some_and(|at| last.is_none_or(|last| at > last));
    replies.any(|(who, at)| who != me && new(at))
}

/// Every thread, open and in all, and mine with someone's reply after my last word.
fn threads(pr: &Pr, me: &str) -> Value {
    if pr.facts.no_comments {
        return Value::Null;
    }
    let last = last_word(pr, me);
    let answered = pr.threads.iter().filter(|t| {
        let replies = t
            .replies
            .iter()
            .map(|(who, at)| (who.as_str(), at.as_str()));
        t.by == me && answered(replies, me, last)
    });
    json!({"open": pr.threads.iter().filter(|t| !t.resolved).count(), "total": pr.threads.len(),
        "replied": answered.count()})
}

/// Everyone else asked for a review or who gave one, each with their last verdict.
fn reviewers(pr: &Pr, me: &str) -> Vec<Value> {
    let mut who: Vec<&String> = Vec::new();
    for id in pr.reviewers.iter().chain(pr.reviews.iter().map(|r| &r.0)) {
        if id != me && *id != pr.author && !who.contains(&id) {
            who.push(id);
        }
    }
    let name = |id: &String| pr.names.get(id).unwrap_or(id).clone();
    who.into_iter()
        .map(|id| json!({"name": name(id), "verdict": verdict(pr, id).unwrap_or("unanswered")}))
        .collect()
}

/// Someone's last verdict: a comment after an approval or a change request does not take it back.
pub fn verdict(pr: &Pr, who: &str) -> Option<&'static str> {
    let mut said: Vec<_> = pr.reviews.iter().filter(|r| r.0 == who).collect();
    said.sort_by_key(|r| iso_offset_ms(&r.2));
    let decided = said.iter().rfind(|r| r.1 != "commented");
    decided.or(said.last()).map(|r| r.1)
}
