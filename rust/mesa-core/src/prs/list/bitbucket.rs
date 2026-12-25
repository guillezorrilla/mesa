//! A Bitbucket Cloud repo's pull requests for `mesa prs` (prs/bitbucket.ts `readBitbucket`, its `Pr`
//! schema checked as zod checks it, and `facts`).

use std::collections::HashMap;

use serde_json::Value;

use crate::prs::list::pr::{DONE_DAYS, Listed, Pr, Read, Thread};
use crate::prs::reach::bitbucket::{BATCH, batch, me, number_of, run};
use crate::prs::reach::failure::ReadFailure;
use crate::prs::reach::fields::{int, nullish, obj, optional, person, text, user};
use crate::prs::show::bitbucket_comments::root_of;
use crate::shared::at_once::at_once;

/// The states a list with the closed ones asks for, in twg's words, the open ones first.
pub(super) const STATES: [&str; 4] = ["OPEN", "MERGED", "DECLINED", "SUPERSEDED"];

/// `repo`'s pull requests in `state` as one query says them, 50 at most, closed ones of the last days alone.
pub(super) fn found(repo: &str, state: &str) -> Option<Result<Vec<Value>, ReadFailure>> {
    let mut query = vec!["bitbucket", "pull-requests", "query", "--repo", repo];
    query.extend(["--state", state, "--limit", "50"]);
    let days = format!("{DONE_DAYS}d");
    // shortcut: Bitbucket does not say when one was declined, so a later comment lists it again. The 50 are
    // everyone's; ask by reviewer when a repository closes more in that time.
    match state {
        "OPEN" => {}
        "MERGED" => query.extend(["--merged-since", &days]),
        _ => query.extend(["--updated-since", &days]),
    }
    let found = run(&query)?;
    Some(found.and_then(|raw| match raw {
        // Each has its number.
        Value::Array(all) if all.iter().all(|pr| number_of(pr).is_some()) => Ok(all),
        _ => Err(("invalid-data", None)),
    }))
}

/// `readBitbucket`: who I am and the repo's open PRs (50 at most), with `done` also the ones closed in
/// the last days, read in batches of 25.
pub fn read(repo: &str, done: bool) -> Option<Read> {
    // Both run before either is judged.
    let who = me(repo);
    let states = if done { &STATES[..] } else { &STATES[..1] };
    let lists = at_once(states.iter(), |state| found(repo, state));
    let me = match who {
        Ok(me) => me,
        Err(("timeout", _)) => return None,
        Err(failure) => return Some(Err(failure)),
    };
    let mut ids: Vec<String> = Vec::new();
    for (state, some) in states.iter().zip(lists) {
        match some {
            // One that closed between two of the reads is in both.
            Some(Ok(some)) => {
                let some = some.iter().filter_map(number_of);
                let new: Vec<_> = some.filter(|id| !ids.contains(id)).collect();
                ids.extend(new);
            }
            // The open ones are worth having without the closed ones.
            _ if *state != "OPEN" => {}
            Some(Err(failure)) => return Some(Err(failure)),
            None => return None,
        }
    }
    let (mut prs, mut missing) = (Vec::new(), Vec::new());
    for some in ids.chunks(BATCH) {
        let found = match batch(repo, some)? {
            Ok(found) => found,
            Err(failure) => return Some(Err(failure)),
        };
        missing.extend(found.missing.into_iter().map(Some));
        for raw in &found.prs {
            match facts(raw, &me) {
                Some(pr) => prs.push(pr),
                // One with no number is among the missing already.
                None => missing.extend(number_of(raw).map(Some)),
            }
        }
    }
    Some(Ok(Listed { me, prs, missing }))
}

/// `Pr` checked, then `facts`: approvals and change requests are reviews, and a reviewer's
/// comments are their review (#808), dated by their latest one.
pub fn facts(v: &Value, me: &str) -> Option<Pr> {
    let pr = v.as_object()?;
    let number = int(pr.get("id")?)?;
    let title = text(pr, "title")?;
    nullish(pr, "description", Value::as_str)?;
    let state = crate::prs::reach::bitbucket::state_of(text(pr, "state")?)?;
    let updated = text(pr, "updated_on")?;
    let url = text(obj(obj(pr, "links")?, "html")?, "href")?;
    if !crate::shared::formats::https_url::https_url(url) {
        return None;
    }
    let branch = text(obj(obj(pr, "source")?, "branch")?, "name")?;
    text(obj(obj(pr, "destination")?, "branch")?, "name")?;
    let (author, author_name) = person(pr.get("author")?)?;
    let reviewers = pr.get("reviewers")?.as_array()?;
    let people = reviewers.iter().chain(
        pr.get("participants")?
            .as_array()?
            .iter()
            .map(|p| &p["user"]),
    );
    let mut names: HashMap<String, String> = people.filter_map(person).collect();
    let reviewers = reviewers.iter().map(user).collect::<Option<Vec<_>>>()?;
    let mut decided = Vec::new();
    for p in pr.get("participants")?.as_array()? {
        let p = p.as_object()?;
        let who = user(p.get("user")?)?;
        let approved = p.get("approved")?.as_bool()?;
        let word = match p.get("state")? {
            Value::Null => None,
            s => Some(s.as_str()?),
        };
        let on = match p.get("participated_on")? {
            Value::Null => None,
            s => Some(s.as_str()?),
        };
        let state = if approved {
            "approved"
        } else if word == Some("changes_requested") {
            "changes"
        } else {
            continue;
        };
        decided.push((who, state, on.unwrap_or(updated).to_owned()));
    }
    // posted: not deleted and not someone's pending draft.
    let mut comments = Vec::new();
    let mut threads: Vec<(Value, Thread)> = Vec::new();
    let mut replies = Vec::new();
    let all = pr.get("_comments")?.as_array()?;
    for c in all {
        let c = c.as_object()?;
        let id = c.get("id")?;
        int(id)?;
        text(obj(c, "content")?, "raw")?;
        let inline = optional(c, "inline", |i| {
            let i = i.as_object()?;
            text(i, "path")?;
            nullish(i, "to", int)?;
            Some(())
        })?;
        let parent = optional(c, "parent", |p| int(p.as_object()?.get("id")?))?;
        let (who, name) = person(c.get("user")?)?;
        let at = text(c, "created_on")?;
        let deleted = c.get("deleted")?.as_bool()?;
        let pending = c.get("pending")?.as_bool()?;
        let resolved = nullish(c, "resolution", Value::as_object)?.is_some();
        if !deleted && !pending {
            if parent.is_some() {
                replies.push((root_of(all, id), (who.clone(), at.to_owned())));
            } else if inline.is_some() {
                let thread = Thread {
                    by: who.clone(),
                    resolved,
                    replies: Vec::new(),
                };
                threads.push((id.clone(), thread));
            }
            names.insert(who.clone(), name);
            comments.push((who, at.to_owned()));
        }
    }
    for (root, reply) in replies {
        if let Some((_, thread)) = threads.iter_mut().find(|(id, _)| *id == root) {
            thread.replies.push(reply);
        }
    }
    let mut commits = Vec::new();
    for c in pr.get("_commits")?.as_array()? {
        commits.push(text(c.as_object()?, "date")?.to_owned());
    }
    // lastComment: a Map in first-comment order, each keeping its latest time.
    let mut last: Vec<(String, String)> = Vec::new();
    for (who, at) in comments.iter().filter(|c| c.0 != author) {
        match last.iter_mut().find(|(w, _)| w == who) {
            Some(seen) if crate::shared::text::collate::js_cmp(&seen.1, at).is_lt() => {
                seen.1 = at.clone()
            }
            Some(_) => {}
            None if crate::shared::text::collate::js_cmp("", at).is_lt() => {
                last.push((who.clone(), at.clone()))
            }
            None => {}
        }
    }
    let commented = last
        .into_iter()
        .filter(|(who, _)| !decided.iter().any(|d| &d.0 == who))
        .map(|(who, at)| (who, "commented", at))
        .collect::<Vec<_>>();
    let reviews = decided.into_iter().chain(commented).collect();
    Some(Pr {
        number: crate::shared::formats::js_json::number(number),
        title: title.to_owned(),
        url: url.to_owned(),
        branch: branch.to_owned(),
        updated_at: updated.to_owned(),
        requested: reviewers.iter().any(|r| r == me),
        reviewers,
        names,
        author,
        author_name,
        state,
        reviews,
        threads: threads.into_iter().map(|(_, thread)| thread).collect(),
        comments,
        commits,
        facts: crate::prs::queue::bitbucket::facts(v, me),
    })
}
