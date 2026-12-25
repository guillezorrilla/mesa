//! A Bitbucket Cloud repo's open pull requests for `mesa prs` (prs/bitbucket.ts `readBitbucket`
//! over bitbucket-pr.ts `twg`, its `Pr` schema checked as zod checks it, and `facts`).

use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::prs::list::{DONE_DAYS, Failure, Pr, Read, Thread};
use crate::shared::at_once::at_once;

/// JSON_OUT: twg's JSON alone on stdout, also under an agent.
const JSON_OUT: [&str; 4] = ["--output", "json", "--output-summary", "none"];
/// BATCH: the most numbers one `pull-requests get` takes.
pub const BATCH: usize = 25;

/// `twg`: one call, 60 s, its JSON answer.
pub fn twg(args: &[&str]) -> Option<Result<Value, Failure>> {
    twg_within(args, 60)
}

pub(super) fn twg_within(args: &[&str], seconds: u64) -> Option<Result<Value, Failure>> {
    let all: Vec<&str> = args.iter().chain(&JSON_OUT).copied().collect();
    crate::code::programs::twg(&all, seconds).map(crate::prs::list::json_of)
}

/// Who I am in `repo`: the account of the token Mesa keeps on a machine, else the one twg is signed in to.
pub fn me(repo: &str) -> Result<String, Failure> {
    if let Some(me) = crate::code::bitbucket::me(repo) {
        return Ok(me);
    }
    let who = twg(&["whoami"]).unwrap_or(Err(("timeout", None)))?;
    me_of(&who).ok_or(("invalid-data", None))
}

/// The account id of `twg whoami`'s answer.
fn me_of(whoami: &Value) -> Option<String> {
    whoami["data"]["accountId"].as_str().map(str::to_owned)
}

/// The numbers of `repo`'s pull requests in `state`, 50 at most, closed ones of the last days alone.
fn numbers(repo: &str, state: &str) -> Option<Result<Vec<String>, Failure>> {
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
    let found = twg(&query)?;
    Some(found.and_then(|raw| open_ids(&raw).ok_or(("invalid-data", None))))
}

/// `readBitbucket`: who I am and the repo's open PRs (50 at most), with `done` also the ones closed in
/// the last days, read in batches of 25.
pub fn read(repo: &str, done: bool) -> Option<Read> {
    // Both run before either is judged.
    let who = me(repo);
    let states: &[&str] = match done {
        true => &["OPEN", "MERGED", "DECLINED", "SUPERSEDED"],
        false => &["OPEN"],
    };
    let found = at_once(states.iter(), |state| numbers(repo, state));
    let me = match who {
        Ok(me) => me,
        Err(("timeout", _)) => return None,
        Err(failure) => return Some(Err(failure)),
    };
    let mut ids: Vec<String> = Vec::new();
    for (state, some) in states.iter().zip(found) {
        match some {
            // One that closed between two of the reads is in both.
            Some(Ok(some)) => {
                let new: Vec<_> = some.into_iter().filter(|id| !ids.contains(id)).collect();
                ids.extend(new);
            }
            // The open ones are worth having without the closed ones.
            _ if *state != "OPEN" => {}
            Some(Err(failure)) => return Some(Err(failure)),
            None => return None,
        }
    }
    let mut reads = Vec::new();
    for batch in ids.chunks(BATCH) {
        let mut args: Vec<&str> = vec!["bitbucket", "pull-requests", "get"];
        args.extend(batch.iter().map(String::as_str));
        args.extend(["--comments", "--statuses", "--repo", repo]);
        reads.push(twg(&args)?);
    }
    let mut prs = Vec::new();
    for read in reads {
        match read.map(|raw| details(&raw, &me)) {
            Ok(Some(found)) => prs.extend(found),
            Ok(None) => return Some(Err(("invalid-data", None))),
            Err(failure) => return Some(Err(failure)),
        }
    }
    Some(Ok((me, prs)))
}

/// Pull request `n` with its comments and build statuses.
pub(super) fn whole(repo: &str, n: &str) -> Result<Value, Failure> {
    crate::prs::reach::twg(&[
        "bitbucket",
        "pull-requests",
        "get",
        n,
        "--comments",
        "--statuses",
        "--repo",
        repo,
    ])
}

/// The comments others see: not deleted, and not someone's pending draft.
pub(super) fn posted(all: &[Value]) -> Vec<&Value> {
    all.iter()
        .filter(|c| c["deleted"] != true && c["pending"] != true)
        .collect()
}

/// My Pending drafts among `all`.
pub(super) fn my_drafts<'a>(all: &'a [Value], me: &str) -> impl Iterator<Item = &'a Value> {
    all.iter().filter(move |c| {
        c["pending"] == true && c["deleted"] != true && user(&c["user"]).as_deref() == Some(me)
    })
}

/// The comment at the top of the Bitbucket thread that holds comment `id` of `all`.
pub(super) fn root_of(all: &[Value], id: &Value) -> Value {
    let parent_of = |id: &Value| {
        all.iter()
            .find(|c| c["id"] == *id)
            .map(|c| c["parent"]["id"].clone())
    };
    let mut at = id.clone();
    let mut hops = 0;
    while let Some(up) = parent_of(&at).filter(|u| !u.is_null()) {
        if hops >= 100 {
            break;
        }
        at = up;
        hops += 1;
    }
    at
}

/// OpenPrs: `[{id}]`, each id as String() writes it.
pub fn open_ids(raw: &Value) -> Option<Vec<String>> {
    let rows = raw.as_array()?;
    rows.iter()
        .map(|r| int(r.as_object()?.get("id")?).map(crate::shared::formats::js_json::number_text))
        .collect()
}

/// Details: a batch's `{items: [{ok: true, data}]}`, else one PR alone.
fn details(raw: &Value, me: &str) -> Option<Vec<Pr>> {
    let batch = || {
        let items = raw.as_object()?.get("items")?.as_array()?;
        items
            .iter()
            .map(|i| {
                let i = i.as_object()?;
                (i.get("ok")? == &Value::Bool(true)).then_some(())?;
                facts(i.get("data")?, me)
            })
            .collect::<Option<Vec<_>>>()
    };
    batch().or_else(|| Some(vec![facts(raw, me)?]))
}

/// `z.number().int()`: a safe integer.
fn int(v: &Value) -> Option<f64> {
    let n = v.as_f64()?;
    (n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0).then_some(n)
}

fn obj<'a>(o: &'a Map<String, Value>, k: &str) -> Option<&'a Map<String, Value>> {
    o.get(k)?.as_object()
}

fn text<'a>(o: &'a Map<String, Value>, k: &str) -> Option<&'a str> {
    o.get(k)?.as_str()
}

/// An optional field: absent, or what `check` accepts (`Some(None)` for absent).
fn optional<'a, T>(
    o: &'a Map<String, Value>,
    k: &str,
    check: impl Fn(&'a Value) -> Option<T>,
) -> Option<Option<T>> {
    o.get(k).map_or(Some(None), |v| check(v).map(Some))
}

/// A nullish field: absent, null, or what `check` accepts.
fn nullish<'a, T>(
    o: &'a Map<String, Value>,
    k: &str,
    check: impl Fn(&'a Value) -> Option<T>,
) -> Option<Option<T>> {
    match o.get(k) {
        None | Some(Value::Null) => Some(None),
        Some(v) => check(v).map(Some),
    }
}

/// User: the account id, else (a former user) the uuid.
pub fn user(v: &Value) -> Option<String> {
    let o = v.as_object()?;
    let id = optional(o, "account_id", Value::as_str)?;
    let uuid = text(o, "uuid")?;
    Some(id.unwrap_or(uuid).to_owned())
}

/// Person: User and the display name.
fn person(v: &Value) -> Option<(String, String)> {
    let name = text(v.as_object()?, "display_name")?;
    Some((user(v)?, name.to_owned()))
}

/// `Pr` checked, then `facts`: approvals and change requests are reviews, and a reviewer's
/// comments are their review (#808), dated by their latest one.
pub fn facts(v: &Value, me: &str) -> Option<Pr> {
    let pr = v.as_object()?;
    let number = int(pr.get("id")?)?;
    let title = text(pr, "title")?;
    nullish(pr, "description", Value::as_str)?;
    let state = match text(pr, "state")? {
        "OPEN" => "open",
        "MERGED" => "merged",
        "DECLINED" | "SUPERSEDED" => "closed",
        _ => return None,
    };
    let updated = text(pr, "updated_on")?;
    let url = text(obj(obj(pr, "links")?, "html")?, "href")?;
    if !crate::prs::list::https_url(url) {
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
