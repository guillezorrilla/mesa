//! `mesa prs resolve` (prs/thread-resolve.ts `resolveAction` over github-resolve.ts): one review
//! thread on a GitHub pull request resolved, or opened again, by a person (a review session may
//! not: it reads untrusted PR text, ADR-0024), kept as a connection receipt. The phone's resolve
//! reads it.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::prs::reach::{gh_graphql, unwrap};

const RESOLVE: &str = "mutation($thread: ID!) {
  resolveReviewThread(input: {threadId: $thread}) { thread { id isResolved } }
}";
const UNRESOLVE: &str = "mutation($thread: ID!) {
  unresolveReviewThread(input: {threadId: $thread}) { thread { id isResolved } }
}";
const THREAD: &str = "query($thread: ID!) {
  node(id: $thread) {
    ... on PullRequestReviewThread { pullRequest { number repository { nameWithOwner } } }
  }
}";

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let project = call.one("project")?;
    let number = crate::prs::reach::number(call.one("number")?);
    let thread = call.one("thread")?;
    let resolved = !call.values.given("reopen");
    let done = match resolve(call, project, number, thread, resolved)? {
        Ok(done) => done,
        Err(failure) => return Some(failure.answer(json)),
    };
    let word = if resolved { "Resolved" } else { "Reopened" };
    let n = crate::shared::formats::js_json::number_text(number);
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "connection",
        summary: format!("{word} a thread on {project} #{n}"),
        project: Some(project.to_owned()),
        inputs: json!({"project": project, "number": crate::shared::formats::js_json::number(number), "thread": thread, "resolved": resolved}),
        outputs: json!({"provider": "github"}),
        ..Default::default()
    };
    let kept = crate::receipts::write::record(call, action)?;
    let text = format!("{word} {}", done["thread"].as_str().unwrap_or_default());
    Some(crate::receipts::write::recorded(json, done, &text, kept))
}

/// `resolveAction`: refused in a review session, off GitHub, and for a thread on another PR,
/// before any write; then the mutation, `{thread, resolved}`.
fn resolve(
    call: &Call,
    project: &str,
    number: f64,
    thread: &str,
    resolved: bool,
) -> Option<Result<Value, Failure>> {
    let dir = crate::profile::context::path(call, "sessions")?;
    let (session, _) = crate::sessions::record::store::caller(
        &crate::profile::context::name(call)?,
        std::path::Path::new(&dir),
    )?;
    if let Some(s) = session.filter(|s| {
        crate::shared::formats::js_json::truthy(s.get("review").unwrap_or(&Value::Null))
    }) {
        let id = s.get("id").and_then(Value::as_str).unwrap_or_default();
        return Some(Err(Failure::new(
            "usage",
            format!("review session {id} cannot resolve threads; a person does"),
        )));
    }
    let at = match crate::prs::reach::reach(call, project)? {
        Ok(at) => at,
        Err(failure) => return Some(Err(failure)),
    };
    if at.provider != "github" {
        let message = format!("{project} is on Bitbucket; Mesa resolves threads on GitHub only");
        return Some(Err(Failure::new("usage", message)));
    }
    let name = format!(
        "{project} #{}",
        crate::shared::formats::js_json::number_text(number)
    );
    // The receipt names this PR, so a thread on any other is refused before a write.
    let on = gh_graphql(&at.repo, THREAD, &[("thread", thread)], &[]).and_then(|raw| {
        let node = raw
            .get("data")
            .and_then(|d| d.get("node"))
            .ok_or(("invalid-data", None))?;
        let pr = node.get("pullRequest").filter(|p| p.is_object());
        Ok(pr.map(|p| {
            (
                p["repository"]["nameWithOwner"]
                    .as_str()
                    .unwrap_or_default()
                    .to_lowercase(),
                p["number"].as_f64(),
            )
        }))
    });
    let on = match unwrap(at.cli(), on) {
        Ok(on) => on,
        Err(failure) => return Some(Err(failure)),
    };
    if on != Some((at.repo.to_lowercase(), Some(number))) {
        return Some(Err(Failure::new(
            "not_found",
            format!("{thread} is not a review thread on {name}"),
        )));
    }
    let (query, key) = if resolved {
        (RESOLVE, "resolveReviewThread")
    } else {
        (UNRESOLVE, "unresolveReviewThread")
    };
    let done = gh_graphql(&at.repo, query, &[("thread", thread)], &[]).and_then(|raw| {
        let t = raw
            .get("data")
            .and_then(|d| d.get(key))
            .and_then(|d| d.get("thread"));
        let t = t.ok_or(("invalid-data", None))?;
        match (t["id"].as_str(), t["isResolved"].as_bool()) {
            (Some(id), Some(r)) => Ok(json!({"thread": id, "resolved": r})),
            _ => Err(("invalid-data", None)),
        }
    });
    Some(unwrap(at.cli(), done))
}
