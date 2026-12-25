//! What `twg` says of a Bitbucket pull request for its place in the queue: most of it in the list's
//! batch, its size and conflicts with two calls of its own, and whether I may merge with one per repository.

use serde_json::{Value, json};

use super::Facts;
use crate::prs::checks::row::{bitbucket_check, rolled_up};
use crate::prs::list::pr::Pr;
use crate::prs::reach::bitbucket::{BATCH, head_of, run_within, unread};
use crate::prs::show::bitbucket::{diffstat, known_sum};
use crate::prs::show::bitbucket_comments::my_drafts;
use crate::shared::at_once::at_once;
use crate::shared::formats::js_json::number_text;

/// How many pull requests are read side by side.
const TOGETHER: usize = 8;
const SECONDS: u64 = 20;

/// What the batch says of one pull request.
pub(in crate::prs) fn facts(pr: &Value, me: &str) -> Facts {
    let no_comments = unread(pr, "pull request comments");
    let statuses = pr["_statuses"]
        .as_array()
        .filter(|_| !unread(pr, "pull request statuses"));
    let checks = statuses.map(|all| {
        let all: Vec<Value> = all.iter().map(bitbucket_check).collect();
        let failing = all.iter().filter(|c| c["state"] == "failing").count();
        json!({"state": rolled_up(&all).as_str().unwrap_or("none"), "failing": failing})
    });
    let comments = pr["_comments"].as_array().filter(|_| !no_comments);
    Facts {
        draft: pr["draft"].as_bool(),
        checks: checks.unwrap_or_default(),
        unsent: comments.map(|all| my_drafts(all, me).count() as u64),
        no_comments,
        no_commits: unread(pr, "pull request commits"),
        head: head_of(pr).map(str::to_owned),
        ..Facts::default()
    }
}

/// Whether I may merge in `repo`, on all of `prs`, and the size of each and whether an open one conflicts.
/// What does not read stays unknown.
/// shortcut: the first 25 of a repository, so the list ends in time; read more when a person has more waiting.
pub(in crate::prs) fn read_each<'a>(repo: &str, prs: impl Iterator<Item = &'a mut Pr>) {
    let mut prs: Vec<&mut Pr> = prs.collect();
    if prs.is_empty() {
        return;
    }
    std::thread::scope(|s| {
        let may_merge = s.spawn(|| may_merge(repo));
        let first = prs.len().min(BATCH);
        read_first(repo, &mut prs[..first]);
        let may_merge = may_merge.join().unwrap_or_default();
        for pr in &mut prs {
            pr.facts.may_merge = may_merge;
        }
    });
}

/// The most repositories one look at those I may write to gives.
const MINE: usize = 100;

/// Whether `repo` is among those its workspace lets me write to; not known when there are more than one
/// look gives.
fn may_merge(repo: &str) -> Option<bool> {
    let workspace = format!("--workspace={}", repo.split('/').next()?);
    let limit = MINE.to_string();
    let args = ["bitbucket", "repo", "query", "--role", "contributor"];
    let rest = ["--limit", &limit, &workspace];
    let found = run_within(&[&args[..], &rest].concat(), SECONDS)?.ok()?;
    let found = found.as_array()?;
    let named = |r: &Value| Some(r["full_name"].as_str()?.eq_ignore_ascii_case(repo));
    match found.iter().any(|r| named(r) == Some(true)) {
        true => Some(true),
        false => (found.len() < MINE).then_some(false),
    }
}

fn read_first(repo: &str, prs: &mut [&mut Pr]) {
    for some in prs.chunks_mut(TOGETHER) {
        at_once(some.iter_mut(), |pr| {
            let n = number_text(pr.number.as_f64().unwrap_or_default());
            pr.facts.size = size(repo, &n).unwrap_or_default();
            if pr.state == "open" {
                pr.facts.conflict = conflict(repo, &n);
            }
        });
        // Bitbucket that answers for none of them would keep the list waiting for the rest.
        if some.iter().all(|pr| pr.facts.size == [None; 3]) {
            break;
        }
    }
}

fn read(repo: &str, what: &str, n: &str) -> Option<Value> {
    let args = ["bitbucket", "pull-requests", what, n, "--repo", repo];
    run_within(&args, SECONDS)?.ok()
}

fn size(repo: &str, n: &str) -> Option<[Option<u64>; 3]> {
    let files = diffstat(&read(repo, "diffstat", n)?)?;
    let [added, deleted] = ["additions", "deletions"].map(|k| known_sum(&files, k));
    Some([added, deleted, Some(files.len() as u64)])
}

/// Whether any file conflicts.
pub(in crate::prs) fn conflict(repo: &str, n: &str) -> Option<bool> {
    Some(!read(repo, "conflicts", n)?.as_array()?.is_empty())
}
