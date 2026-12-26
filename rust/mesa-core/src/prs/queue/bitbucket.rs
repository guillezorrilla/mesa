//! What `twg` says of a Bitbucket pull request for its place in the queue: most of it in the list's
//! batch, its size and conflicts with two calls of its own, and whether I may merge with one per repository.

use serde_json::{Value, json};

use super::Facts;
use crate::prs::checks::row::{bitbucket_check, rolled_up};
use crate::prs::reach::bitbucket::{LIMITED, head_of, run_within, unread};
use crate::prs::reach::failure::ReadFailure;
use crate::prs::show::bitbucket::{diffstat, known_sum};
use crate::prs::show::bitbucket_comments::my_drafts;
use crate::shared::at_once::at_once;

/// How many pull requests of one repository are read side by side: half of what `twg` may run at once, so a
/// slow one leaves room for the others.
const TOGETHER: usize = 4;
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

/// What a pull request that shows is asked for with calls of its own; none for what is not asked.
pub(in crate::prs) struct Own<'a> {
    pub number: &'a str,
    asks: (bool, bool),
    pub size: Option<Result<[Option<u64>; 3], ReadFailure>>,
    pub conflict: Option<Result<bool, ReadFailure>>,
    /// It was asked for, and the limit did not cut it short.
    pub answered: bool,
}

impl<'a> Own<'a> {
    pub fn new(number: &'a str, size: bool, conflict: bool) -> Self {
        Own {
            number,
            asks: (size, conflict),
            size: None,
            conflict: None,
            answered: false,
        }
    }
}

/// The most repositories one look at those I may write to gives.
const MINE: usize = 100;

/// The repositories of a workspace that I may write to, as one look gives them.
#[derive(Clone)]
pub(in crate::prs) struct Writable(Vec<String>);

impl Writable {
    /// Whether `repo` is among them; not known when there are more than one look gives.
    pub fn has(&self, repo: &str) -> Option<bool> {
        match self.0.iter().any(|name| name.eq_ignore_ascii_case(repo)) {
            true => Some(true),
            false => (self.0.len() < MINE).then_some(false),
        }
    }
}

pub(in crate::prs) fn writable(workspace: &str) -> Result<Writable, ReadFailure> {
    let workspace = format!("--workspace={workspace}");
    let limit = MINE.to_string();
    let args = ["bitbucket", "repo", "query", "--role", "contributor"];
    let rest = ["--limit", &limit, &workspace];
    let found = asked(&[&args[..], &rest].concat())?;
    let found = found.as_array().ok_or(("invalid-data", None))?;
    let name = |r: &Value| r["full_name"].as_str().unwrap_or_default().to_owned();
    Ok(Writable(found.iter().map(name).collect()))
}

/// Asks what each of `all` asks for; whether Bitbucket asked Mesa to wait, which ends it.
pub(in crate::prs) fn read_each(repo: &str, all: &mut [Own]) -> bool {
    for some in all.chunks_mut(TOGETHER) {
        at_once(some.iter_mut(), |own| {
            own.size = own.asks.0.then(|| size(repo, own.number));
            own.conflict = own.asks.1.then(|| conflict(repo, own.number));
            own.answered = !matches!(own.size, Some(Err((LIMITED, _))))
                && !matches!(own.conflict, Some(Err((LIMITED, _))));
        });
        if some.iter().any(|own| !own.answered) {
            return true;
        }
        // Bitbucket that answers for none of them would keep the list waiting for the rest.
        if some.iter().all(|own| matches!(own.size, Some(Err(_)))) {
            break;
        }
    }
    false
}

fn asked(args: &[&str]) -> Result<Value, ReadFailure> {
    run_within(args, SECONDS).unwrap_or(Err(("timeout", None)))
}

fn read(repo: &str, what: &str, n: &str) -> Result<Value, ReadFailure> {
    asked(&["bitbucket", "pull-requests", what, n, "--repo", repo])
}

fn size(repo: &str, n: &str) -> Result<[Option<u64>; 3], ReadFailure> {
    let files = diffstat(&read(repo, "diffstat", n)?).ok_or(("invalid-data", None))?;
    let [added, deleted] = ["additions", "deletions"].map(|k| known_sum(&files, k));
    Ok([added, deleted, Some(files.len() as u64)])
}

/// Whether any file conflicts.
pub(in crate::prs) fn conflict(repo: &str, n: &str) -> Result<bool, ReadFailure> {
    let files = read(repo, "conflicts", n)?;
    let files = files.as_array().ok_or(("invalid-data", None))?;
    Ok(!files.is_empty())
}
