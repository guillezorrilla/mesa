//! One Bitbucket pull request read in full for `mesa prs show` (bitbucket-show.ts `showBitbucket`),
//! through `twg`.

use serde_json::{Map, Value, json};

use super::PrRead;
use crate::prs::bitbucket::{posted, root_of, whole};
use crate::prs::checks::row::{bitbucket_check, order_checks, rolled_up};
use crate::prs::list::{Failure as ReadFailure, text};
use crate::prs::reach::twg;

/// `showBitbucket`: who I am and the PR with its comments, and its diffstat, through `twg`.
pub fn show_bitbucket(repo: &str, number: f64) -> Result<PrRead, ReadFailure> {
    let n = crate::shared::formats::js_json::number_text(number);
    // Read together in core: every read runs before any is judged.
    let who = twg(&["whoami"]);
    let got = whole(repo, &n);
    let stat = twg(&["bitbucket", "pull-requests", "diffstat", &n, "--repo", repo]);
    let me = crate::prs::bitbucket::me_of(&who?).ok_or(("invalid-data", None))?;
    let raw = got?;
    let files = diffstat(&stat?).ok_or(("invalid-data", None))?;
    bitbucket_read(&raw, &me, files).ok_or(("invalid-data", None))
}

/// Diffstat: each file's path (an added one has no `old`, a deleted one no `new`) and counts.
fn diffstat(raw: &Value) -> Option<Vec<Value>> {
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
    let pr = crate::prs::bitbucket::facts(raw, me)?;
    let author_id = pr.author.clone();
    let id_text = |v: &Value| v.as_f64().map(crate::shared::formats::js_json::number_text);
    let user = |c: &Value| crate::prs::bitbucket::user(c.get("user")?);
    let all = raw.get("_comments")?.as_array()?;
    let posted = posted(all);
    let ms = |c: &Value| {
        c["created_on"]
            .as_str()
            .and_then(crate::shared::formats::schema::iso_offset_ms)
    };
    let mut last: Vec<(Value, &Value)> = Vec::new();
    for c in &posted {
        if c["parent"].is_null() || user(c)? != author_id {
            continue;
        }
        let root = root_of(all, &c["id"]);
        match last.iter_mut().find(|(r, _)| *r == root) {
            Some(seen) => {
                if ms(c).zip(ms(seen.1)).is_some_and(|(a, b)| a > b) {
                    seen.1 = c;
                }
            }
            None => last.push((root, c)),
        }
    }
    let mut threads = Vec::new();
    for c in &posted {
        if !c["inline"].is_object() || !c["parent"].is_null() {
            continue;
        }
        let mut row = json!({"id": id_text(&c["id"])?, "author": user(c)?, "path": c["inline"]["path"],
            "line": match &c["inline"]["to"] { Value::Null => Value::Null, v => v.clone() },
            "body": c["content"]["raw"], "resolved": !c["resolution"].is_null()});
        if let Some((_, reply)) = last.iter().find(|(r, _)| *r == c["id"]) {
            row["lastReply"] =
                json!({"author": reply["user"]["display_name"], "body": reply["content"]["raw"]});
        }
        threads.push(row);
    }
    let drafts: Vec<Value> = all
        .iter()
        .filter(|c| c["pending"] == true && c["deleted"] != true && user(c).as_deref() == Some(me))
        .map(draft_of)
        .collect::<Option<_>>()?;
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
    detail.insert("additions".into(), json!(sum("additions")));
    detail.insert("deletions".into(), json!(sum("deletions")));
    detail.insert("checks".into(), checks);
    detail.insert("checkList".into(), json!(check_list));
    detail.insert("autoMerge".into(), Value::Null);
    detail.insert("drafts".into(), json!(drafts));
    detail.insert("files".into(), json!(files));
    Some(PrRead {
        me: me.to_owned(),
        pr,
        detail,
        threads,
    })
}

/// bitbucket-pr.ts `draftOf`: a comment as a draft; no inline anchor is the summary, a parent
/// makes it a reply.
pub fn draft_of(c: &Value) -> Option<Value> {
    let id = crate::shared::formats::js_json::number_text(c.get("id")?.as_f64()?);
    let inline = c.get("inline").filter(|i| i.is_object());
    let mut d = json!({"id": id,
        "path": inline.map_or(Value::Null, |i| i["path"].clone()),
        "line": inline.map_or(Value::Null, |i| match &i["to"] { Value::Null => Value::Null, v => v.clone() }),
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
