//! A GitHub repo's pull requests for `mesa prs` (prs/github.ts `readGithub` over github-pr.ts `toPr`,
//! checked as its zod schema checks them).

use std::collections::HashMap;

use serde_json::Value;

use crate::prs::list::pr::{DONE_DAYS, Listed, Pr, Read, Thread};
use crate::prs::queue::github::{LIST_FACTS, facts};
use crate::prs::reach::failure::json_of;
use crate::prs::reach::github::{login, nodes, repo_vars, text};
use crate::shared::formats::https_url::https_url;
use crate::shared::formats::js_json::number_text;

/// The open pull requests, and with `done` the closed ones that search finds, in one call.
/// shortcut: the newest 30 closed ones, as GitHub refuses a call that may give 500,000 nodes.
fn query(done: bool) -> String {
    let (given, search) = if done {
        (
            ", $done: String!",
            "  done: search(query: $done, type: ISSUE, first: 30) { nodes { ...PrFacts ...ListFacts } }\n",
        )
    } else {
        ("", "")
    };
    format!(
        "query($owner: String!, $name: String!{given}) {{
  viewer {{ login }}
  repository(owner: $owner, name: $name) {{
    viewerPermission
    pullRequests(states: OPEN, first: 50, orderBy: {{field: UPDATED_AT, direction: DESC}}) {{
      nodes {{ ...PrFacts ...ListFacts }}
    }}
  }}
{search}}}
{LIST_FACTS}{PR_FACTS}"
    )
}

/// github-pr.ts's PR_FACTS, as core sends them.
pub const PR_FACTS: &str = "fragment PrFacts on PullRequest {
  number title url headRefName updatedAt state
  author { login }
  reviewRequests(first: 20) { nodes { requestedReviewer { ... on User { login } } } }
  reviews(last: 50) { nodes { author { login } state submittedAt } }
  comments(last: 50) { nodes { author { login } createdAt } }
  commits(last: 50) { nodes { commit { committedDate } } }
  reviewThreads(first: 100) {
    nodes { isResolved comments(last: 50) { nodes { author { login } createdAt state } } }
  }
}";

/// `readGithub`: who I am and the repo's open PRs, with `done` also the ones I reviewed that closed in
/// the last days, or the failed read's `reason` and `detail`; `None` for a gh that does not answer
/// in time or writes what is not UTF-8.
pub fn read(repo: &str, done: bool) -> Option<Read> {
    let (owner, name) = repo_vars(repo);
    let mut fields = vec![
        format!("query={}", query(done)),
        format!("owner={owner}"),
        format!("name={name}"),
    ];
    if done {
        let since = crate::shared::state::now_ms() - DONE_DAYS * 86_400_000;
        let since = crate::shared::state::iso(since);
        fields.push(format!(
            "done=repo:{repo} is:pr is:closed reviewed-by:@me closed:>={since} sort:updated-desc"
        ));
    }
    let mut args = vec!["api", "graphql"];
    args.extend(fields.iter().flat_map(|f| ["-f", f.as_str()]));
    let ran = crate::code::programs::gh(repo, &args, 30)?;
    // gh fails an answer that holds back one field, such as checks its token may not read.
    if !ran.ok
        && let Some(Some(raw)) = crate::shared::formats::js_json::parse(&ran.stdout)
        && let Some(read) = response(&raw, done)
    {
        return Some(Ok(read));
    }
    Some(json_of(ran).and_then(|raw| response(&raw, done).ok_or(("invalid-data", None))))
}

/// Response's schema: the viewer's login and the PR nodes, each read by itself.
fn response(raw: &Value, done: bool) -> Option<Listed> {
    let data = raw.get("data")?;
    let me = data.get("viewer")?.get("login")?.as_str()?.to_owned();
    let repository = data.get("repository")?;
    let may_merge = crate::prs::merge::github::may_merge(repository);
    let mut found: Vec<&Value> = nodes(repository.get("pullRequests")?)?.iter().collect();
    // The open ones are worth having without the closed ones.
    if done {
        found.extend(data.get("done").and_then(nodes).into_iter().flatten());
    }
    let (mut prs, mut missing) = (Vec::new(), Vec::new());
    for node in found {
        match to_pr(node, &me) {
            Some(pr) => prs.push(pr),
            // GitHub gives null for one it could not read.
            None => missing.push(node["number"].as_f64().map(number_text)),
        }
    }
    for pr in &mut prs {
        pr.facts.may_merge = may_merge;
    }
    // With an error in the answer, no checks may be checks that were held back.
    if raw.get("errors").is_some() {
        for pr in &mut prs {
            if pr.facts.checks["state"] == "none" {
                pr.facts.checks = Value::Null;
            }
        }
    }
    Some(Listed { me, prs, missing })
}

/// The verdict of a review in GitHub's `state`; none of one not sent yet, or dismissed.
pub(crate) fn verdict_of(state: &str) -> Option<&'static str> {
    match state {
        "PENDING" | "DISMISSED" => None,
        "APPROVED" => Some("approved"),
        "CHANGES_REQUESTED" => Some("changes"),
        _ => Some("commented"),
    }
}

/// `PrNode` checked, then `toPr`.
pub fn to_pr(n: &Value, me: &str) -> Option<Pr> {
    let number = n.get("number")?;
    if number.as_f64()?.fract() != 0.0 {
        return None;
    }
    let url = text(n, "url")?;
    if !https_url(&url) {
        return None;
    }
    let state = match text(n, "state")?.as_str() {
        "OPEN" => "open",
        "MERGED" => "merged",
        "CLOSED" => "closed",
        _ => return None,
    };
    let mut reviewers = Vec::new();
    for r in nodes(n.get("reviewRequests")?)? {
        match r.as_object()?.get("requestedReviewer")? {
            Value::Null => {}
            Value::Object(who) => match who.get("login") {
                None => {}
                Some(Value::String(l)) => reviewers.push(l.clone()),
                Some(_) => return None,
            },
            _ => return None,
        }
    }
    let mut reviews = Vec::new();
    for r in nodes(n.get("reviews")?)? {
        let (author, word) = (login(r, "author")?, text(r, "state")?);
        let at = match r.as_object()?.get("submittedAt")? {
            Value::Null => None,
            v => Some(v.as_str()?.to_owned()),
        };
        if let Some(at) = at.filter(|a| !a.is_empty())
            && let Some(state) = verdict_of(&word)
        {
            reviews.push((author, state, at));
        }
    }
    let mut comments = Vec::new();
    for c in nodes(n.get("comments")?)? {
        comments.push((login(c, "author")?, text(c, "createdAt")?));
    }
    let mut commits = Vec::new();
    for c in nodes(n.get("commits")?)? {
        commits.push(text(c.as_object()?.get("commit")?, "committedDate")?);
    }
    let mut threads = Vec::new();
    for t in nodes(n.get("reviewThreads")?)? {
        let resolved = t.as_object()?.get("isResolved")?.as_bool()?;
        let mut said = Vec::new();
        for c in nodes(t.as_object()?.get("comments")?)? {
            let (author, at, state) = (
                login(c, "author")?,
                text(c, "createdAt")?,
                text(c, "state")?,
            );
            // `submitted`: my pending drafts are not events yet.
            if state != "PENDING" {
                said.push((author, at));
            }
        }
        if let Some(((by, _), replies)) = said.split_first() {
            threads.push(Thread {
                by: by.clone(),
                resolved,
                replies: replies.to_vec(),
            });
            comments.extend(said);
        }
    }
    // Conversation comments first, then each thread's, as toPr spreads them.
    Some(Pr {
        number: number.clone(),
        title: text(n, "title")?,
        url,
        branch: text(n, "headRefName")?,
        updated_at: text(n, "updatedAt")?,
        author_name: login(n, "author")?,
        author: login(n, "author")?,
        state,
        requested: reviewers.iter().any(|r| r == me),
        reviewers,
        names: HashMap::new(),
        reviews,
        comments,
        commits,
        threads,
        facts: facts(n),
    })
}
