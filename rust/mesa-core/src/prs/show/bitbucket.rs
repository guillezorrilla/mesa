//! One Bitbucket pull request read in full for `mesa prs show` (bitbucket-show.ts `showBitbucket`),
//! through `twg`.

use serde_json::{Map, Value, json};

use super::PrRead;
use crate::prs::checks::row::{bitbucket_check, order_checks, rolled_up};
use crate::prs::list::pr::{Pr, last_word};
use crate::prs::queue::{answered, bitbucket::conflict};
use crate::prs::reach::bitbucket::twg;
use crate::prs::reach::bitbucket::whole;
use crate::prs::reach::failure::ReadFailure;
use crate::prs::reach::github::text;
use crate::prs::show::bitbucket_comments::{my_drafts, posted, root_of};

/// `showBitbucket`: who I am and the PR with its comments, and its diffstat, through `twg`.
pub fn show_bitbucket(repo: &str, number: f64) -> Result<PrRead, ReadFailure> {
    let n = crate::shared::formats::js_json::number_text(number);
    // Read together in core: every read runs before any is judged.
    let who = crate::prs::reach::bitbucket::me(repo);
    let got = whole(repo, &n);
    let stat = twg(&["bitbucket", "pull-requests", "diffstat", &n, "--repo", repo]);
    let me = who?;
    let raw = got?;
    let files = diffstat(&stat?).ok_or(("invalid-data", None))?;
    let mut read = bitbucket_read(&raw, &me, files).ok_or(("invalid-data", None))?;
    if read.pr.state == "open" {
        read.pr.facts.conflict = conflict(repo, &n);
    }
    Ok(read)
}

/// Diffstat: each file's path (an added one has no `old`, a deleted one no `new`) and counts.
pub fn diffstat(raw: &Value) -> Option<Vec<Value>> {
    raw.as_array()?
        .iter()
        .map(|f| {
            let side = |k: &str| match f.get(k) {
                None | Some(Value::Null) => Some(None),
                Some(s) => Some(Some(text(s, "path")?)),
            };
            let path = side("new")?.or(side("old")?).unwrap_or_default();
            Some(json!({"path": path, "additions": f.get("lines_added")?.as_i64()?, "deletions": f.get("lines_removed")?.as_i64()?}))
        })
        .collect()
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
    let sum = |k: &str| files.iter().filter_map(|f| f[k].as_i64()).sum::<i64>();
    let mut detail = Map::new();
    detail.insert(
        "body".into(),
        json!(raw["description"].as_str().unwrap_or_default()),
    );
    detail.insert("base".into(), raw["destination"]["branch"]["name"].clone());
    detail.insert("headRef".into(), raw["source"]["branch"]["name"].clone());
    if let Some(sha) = raw["source"]["commit"]["hash"].as_str() {
        detail.insert("headSha".into(), json!(sha));
    }
    if let Some(sha) = raw["destination"]["commit"]["hash"].as_str() {
        detail.insert("baseSha".into(), json!(sha));
    }
    let repo = |side: &str| raw[side]["repository"]["full_name"].as_str();
    if let Some(fork) = repo("source").filter(|from| Some(*from) != repo("destination")) {
        detail.insert("headRepo".into(), json!(fork));
    }
    detail.insert("additions".into(), json!(sum("additions")));
    detail.insert("deletions".into(), json!(sum("deletions")));
    detail.insert("checks".into(), checks);
    detail.insert("checkList".into(), json!(check_list));
    detail.insert("autoMerge".into(), Value::Null);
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

/// How far apart a verdict and the words sent with it are at most.
/// shortcut: Bitbucket ties no comment to an approval, so the time says which one came with it; words
/// written by hand within these two minutes count too.
const SAME_REVIEW_MS: i64 = 120_000;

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
        let replies: Vec<_> = group[1..]
            .iter()
            .filter_map(|c| Some((user(c)?, c["created_on"].as_str()?)))
            .collect();
        let replies = replies.iter().map(|(who, at)| (who.as_str(), *at));
        // Bitbucket's API sends `outdated` without documenting it: a missing one is not outdated.
        let mut row = json!({"id": id.as_f64().map(crate::shared::formats::js_json::number_text)?,
            "author": first["user"]["display_name"], "mine": mine,
            "answered": mine && answered(replies, me, last),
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
        row["comments"] = json!(group.iter().map(comment).collect::<Vec<_>>());
        threads.push(row);
    }
    conversation.sort_by_key(|c| ms(c));
    let mut said: Vec<Value> = conversation.iter().map(comment).collect();
    for (who, verdict, at) in pr.reviews.iter().filter(|review| review.1 != "commented") {
        let decided = crate::shared::formats::schema::iso_offset_ms(at);
        let apart = |c: &Value| Some((ms(c)? - decided?).abs());
        let words = (0..said.len())
            .filter(|&i| conversation[i]["parent"].is_null())
            .filter(|&i| user(conversation[i]).as_ref() == Some(who))
            .filter_map(|i| Some((apart(conversation[i])?, i)))
            .min();
        if let Some((_, i)) = words.filter(|(apart, _)| *apart <= SAME_REVIEW_MS) {
            said[i]["verdict"] = json!(verdict);
        }
    }
    Some((threads, said))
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
