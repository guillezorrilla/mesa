//! One Bitbucket pull request read in full for `mesa prs show` (bitbucket-show.ts `showBitbucket`),
//! through `twg`.

use serde_json::{Map, Value, json};

use super::PrRead;
use crate::prs::checks::row::{bitbucket_check, order_checks, rolled_up};
use crate::prs::list::pr::{Pr, last_word};
use crate::prs::queue::bitbucket::conflict;
use crate::prs::reach::bitbucket::twg;
use crate::prs::reach::bitbucket::whole;
use crate::prs::reach::failure::ReadFailure;
use crate::prs::reach::github::text;
use crate::prs::show::bitbucket_activity::activity;
use crate::prs::show::bitbucket_comments::{my_drafts, posted, root_of};
use crate::prs::show::mark_new;
use crate::shared::formats::js_json::number_text;

/// `showBitbucket`: who I am and the PR with its comments, its diffstat, and whether it conflicts.
pub fn show_bitbucket(repo: &str, number: f64) -> Result<PrRead, ReadFailure> {
    let mut read = begin(repo, number)?;
    if read.pr.state == "open" {
        read.pr.facts.conflict = conflict(repo, &number_text(number)).ok();
    }
    Ok(read)
}

/// `show_bitbucket` with what happened on it, newest first, and with `rules`, of an open one, how its
/// target branch is merged and what blocks that. All that needs the first answer is asked at once.
pub(super) fn show_whole(
    repo: &str,
    number: f64,
    rules: bool,
) -> Result<(PrRead, Vec<Value>), ReadFailure> {
    let mut read = begin(repo, number)?;
    let n = number_text(number);
    let open = read.pr.state == "open";
    let base = read.detail["base"].as_str().unwrap_or_default();
    let draft = read.pr.facts.draft == Some(true);
    let (conflicts, merge, events) = std::thread::scope(|s| {
        let conflicts = open.then(|| s.spawn(|| conflict(repo, &n).ok()));
        let merge = (open && rules)
            .then(|| s.spawn(|| crate::prs::merge::bitbucket::rules(repo, &n, base, draft)));
        let events = activity(repo, number, &read);
        let conflicts = conflicts.and_then(|asked| asked.join().ok()?);
        (conflicts, merge.and_then(|asked| asked.join().ok()), events)
    });
    read.pr.facts.conflict = conflicts;
    if let Some(merge) = merge {
        read.pr.facts.may_merge = merge.may;
        read.detail.insert("merge".into(), merge.json());
    }
    Ok((read, events))
}

/// What needs no other answer: who I am, the PR and its files, side by side.
fn begin(repo: &str, number: f64) -> Result<PrRead, ReadFailure> {
    let n = &number_text(number);
    let (who, got, stat) = std::thread::scope(|s| {
        let who = s.spawn(|| crate::prs::reach::bitbucket::me(repo));
        let got = s.spawn(|| whole(repo, n));
        let stat = twg(&["bitbucket", "pull-requests", "diffstat", n, "--repo", repo]);
        let failed = |_| Err(("failed", None));
        let (who, got) = (who.join(), got.join());
        (
            who.unwrap_or_else(failed),
            got.unwrap_or_else(|_| Err(("failed", None))),
            stat,
        )
    });
    let (me, raw) = (who?, got?);
    let files = diffstat(&stat?).ok_or(("invalid-data", None))?;
    bitbucket_read(&raw, &me, files).ok_or(("invalid-data", None))
}

/// Diffstat: each file's path (an added one has no `old`, a deleted one no `new`) and counts, null for one
/// whose lines Bitbucket does not count, such as a lock file.
pub fn diffstat(raw: &Value) -> Option<Vec<Value>> {
    raw.as_array()?
        .iter()
        .map(|f| {
            let side = |k: &str| match f.get(k) {
                None | Some(Value::Null) => Some(None),
                Some(s) => Some(Some(text(s, "path")?)),
            };
            let path = side("new")?.or(side("old")?).unwrap_or_default();
            Some(json!({"path": path, "additions": f["lines_added"].as_u64(), "deletions": f["lines_removed"].as_u64()}))
        })
        .collect()
}

/// The sum of `key` over the `files` that have it; none when no file does.
pub(in crate::prs) fn known_sum(files: &[Value], key: &str) -> Option<u64> {
    let known: Vec<u64> = files.iter().filter_map(|f| f[key].as_u64()).collect();
    (files.is_empty() || !known.is_empty()).then(|| known.iter().sum())
}

fn bitbucket_read(raw: &Value, me: &str, files: Vec<Value>) -> Option<PrRead> {
    let pr = crate::prs::list::bitbucket::facts(raw, me)?;
    let all = raw.get("_comments")?.as_array()?;
    let (threads, conversation) = said(all, me, &pr)?;
    let drafts: Vec<Value> = my_drafts(all, me).map(draft_of).collect::<Option<_>>()?;
    let check_list: Vec<Value> = raw["_statuses"]
        .as_array()
        .into_iter()
        .flatten()
        .map(bitbucket_check)
        .collect();
    let check_list = order_checks(check_list);
    let checks = rolled_up(&check_list);
    let mut detail = Map::new();
    detail.insert(
        "body".into(),
        json!(raw["description"].as_str().unwrap_or_default()),
    );
    detail.insert("base".into(), raw["destination"]["branch"]["name"].clone());
    detail.insert("headRef".into(), raw["source"]["branch"]["name"].clone());
    if let Some(sha) = crate::prs::reach::bitbucket::head_of(raw) {
        detail.insert("headSha".into(), json!(sha));
    }
    if let Some(sha) = raw["destination"]["commit"]["hash"].as_str() {
        detail.insert("baseSha".into(), json!(sha));
    }
    let repo = |side: &str| raw[side]["repository"]["full_name"].as_str();
    if let Some(fork) = repo("source").filter(|from| Some(*from) != repo("destination")) {
        detail.insert("headRepo".into(), json!(fork));
    }
    detail.insert("additions".into(), json!(known_sum(&files, "additions")));
    detail.insert("deletions".into(), json!(known_sum(&files, "deletions")));
    detail.insert("checks".into(), checks);
    detail.insert("checkList".into(), json!(check_list));
    detail.insert("autoMerge".into(), Value::Null);
    // Two reads of their own, which only `prs show` makes (`show_whole`).
    detail.insert("merge".into(), Value::Null);
    detail.insert("conversation".into(), json!(conversation));
    detail.insert("drafts".into(), json!(drafts));
    detail.insert("files".into(), json!(files));
    Some(PrRead {
        reviewed: None,
        me: me.to_owned(),
        pr,
        detail,
        threads,
    })
}

fn user(comment: &Value) -> Option<String> {
    crate::prs::reach::fields::user(comment.get("user")?)
}

/// What others see of `all` the comments: every inline thread with all its answers, and what sits on
/// no line of `pr`.
fn said(all: &[Value], me: &str, pr: &Pr) -> Option<(Vec<Value>, Vec<Value>)> {
    let last = last_word(pr, me);
    let mut groups: Vec<(Value, Vec<&Value>)> = Vec::new();
    for c in posted(all) {
        let root = root_of(all, &c["id"]);
        match groups.iter_mut().find(|(id, _)| *id == root) {
            Some((_, group)) => group.push(c),
            None => groups.push((root, vec![c])),
        }
    }
    let ms = |c: &Value| {
        c["created_on"]
            .as_str()
            .and_then(crate::shared::formats::schema::iso_offset_ms)
    };
    let comment = |c: &&Value| {
        json!({"author": c["user"]["display_name"], "mine": user(c).as_deref() == Some(me),
        "at": c["created_on"], "body": c["content"]["raw"]})
    };
    let (mut threads, mut conversation) = (Vec::new(), Vec::new());
    for (id, mut group) in groups {
        group.sort_by_key(|c| ms(c));
        let first = group[0];
        // The comment a thread began with can be deleted, its answers left.
        let root = all.iter().find(|c| c["id"] == id).unwrap_or(first);
        if !root["inline"].is_object() {
            conversation.extend(group);
            continue;
        }
        let (line, from, side) = lines(&root["inline"]);
        let mine = first["id"] == id && user(first)? == me;
        let mut comments: Vec<Value> = group.iter().map(comment).collect();
        let answered = mine && mark_new(&mut comments, last);
        // Bitbucket's API sends `outdated` without documenting it: a missing one is not outdated.
        let mut row = json!({"id": id.as_f64().map(crate::shared::formats::js_json::number_text)?,
            "author": first["user"]["display_name"], "mine": mine,
            "answered": answered,
            "path": root["inline"]["path"], "line": line, "from": from, "side": side,
            "body": first["content"]["raw"], "resolved": !root["resolution"].is_null(),
            "outdated": root["inline"]["outdated"] == true});
        let reply = group[1..]
            .iter()
            .rfind(|c| user(c).as_deref() == Some(pr.author.as_str()));
        if let Some(reply) = reply {
            row["lastReply"] =
                json!({"author": reply["user"]["display_name"], "body": reply["content"]["raw"]});
        }
        row["comments"] = json!(comments);
        threads.push(row);
    }
    conversation.sort_by_key(|c| ms(c));
    Some((threads, conversation.iter().map(comment).collect()))
}

/// A comment's line, the first line of its range (null on one line), and the version they are of:
/// `old` only for a removed line, as one both versions have names its new number too.
fn lines(inline: &Value) -> (Value, Value, &'static str) {
    let (line, first, side) = if inline["to"].is_null() && !inline["from"].is_null() {
        (&inline["from"], &inline["start_from"], "old")
    } else {
        (&inline["to"], &inline["start_to"], "new")
    };
    let first = if first == line { &Value::Null } else { first };
    (line.clone(), first.clone(), side)
}

/// bitbucket-pr.ts `draftOf`: a comment as a draft; no inline anchor is the summary, a parent
/// makes it a reply.
pub fn draft_of(c: &Value) -> Option<Value> {
    let id = crate::shared::formats::js_json::number_text(c.get("id")?.as_f64()?);
    let inline = c.get("inline").filter(|i| i.is_object());
    let (line, from, side) = inline.map_or((Value::Null, Value::Null, None), |i| {
        let (line, from, side) = lines(i);
        (line, from, Some(side))
    });
    let mut d = json!({"id": id,
        "path": inline.map_or(Value::Null, |i| i["path"].clone()),
        "line": line, "from": from, "side": side,
        "body": c.get("content")?.get("raw")?.as_str()?});
    if let Some(parent) = c
        .get("parent")
        .and_then(|p| p.get("id"))
        .and_then(Value::as_f64)
    {
        d["replyTo"] = json!(crate::shared::formats::js_json::number_text(parent));
    }
    Some(d)
}
