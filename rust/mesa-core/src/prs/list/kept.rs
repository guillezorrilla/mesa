//! What the list keeps of a Bitbucket repository between two reads, in the profile's `prs/.bitbucket/`:
//! of each pull request what twg said last, without anyone's words, its size and whether it conflicts.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::prs::list::pr::Pr;
use crate::prs::reach::Reached;
use crate::prs::reach::bitbucket::head_of;
use crate::prs::reach::failure::ReadFailure;
use crate::shared::formats::js_json::number_text;
use crate::shared::state::{change_object, now_ms, read_object};

/// `{me, mayMerge, mayMergeAt, closed: {at, rows}, prs: {<number>: {at, seen, raw, size, conflict, asked, acted}}}`.
pub(super) struct Kept {
    file: PathBuf,
    /// When this read began, in ms.
    began: i64,
    pub me: String,
    may_merge: Option<bool>,
    /// When that was asked, in ms; 0 when it did not read.
    may_merge_at: i64,
    /// The list of the closed ones, and when it was read.
    closed: Value,
    /// Whether this read changed it: another one may have kept a newer list meanwhile.
    closed_moved: bool,
    prs: Map<String, Value>,
    /// The numbers this read changed or let go, so that another's work on the file stays.
    changed: Vec<String>,
}

/// A pull request's number, and what the list says of it: when it moved and its comments.
pub(super) type Row = (String, Value);

fn file(call: &Call, repo: &str) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "prs"))
        .join(".bitbucket")
        .join(format!("{repo}.json"))
}

/// An act on a pull request that Bitbucket's list does not tell. When it is over, done or failed, what is
/// kept of it is good only for a list that Bitbucket's limit cuts short.
pub(in crate::prs) struct Acting(Option<(PathBuf, String)>);

pub(in crate::prs) fn acting(call: &Call, at: &Reached, number: f64) -> Acting {
    let kept = || (file(call, &at.repo), number_text(number));
    Acting((at.provider == "bitbucket").then(kept))
}

impl Drop for Acting {
    fn drop(&mut self) {
        let Some((file, n)) = &self.0 else { return };
        change_object(file, |all| {
            let prs = all.entry("prs").or_insert_with(|| json!({}));
            let entry = prs.as_object_mut()?.entry(n).or_insert_with(|| json!({}));
            let entry = entry.as_object_mut()?;
            entry.insert("seen".into(), Value::Null);
            entry.insert("acted".into(), json!(now_ms()));
            Some(())
        });
    }
}

impl Kept {
    pub fn open(call: &Call, repo: &str) -> Kept {
        let file = file(call, repo);
        let all = read_object(&file);
        let text = |key: &str| all.get(key).and_then(Value::as_str).unwrap_or_default();
        let prs = all.get("prs").and_then(Value::as_object);
        Kept {
            me: text("me").to_owned(),
            may_merge: all.get("mayMerge").and_then(Value::as_bool),
            may_merge_at: all
                .get("mayMergeAt")
                .and_then(Value::as_i64)
                .unwrap_or_default(),
            closed: all.get("closed").cloned().unwrap_or_default(),
            closed_moved: false,
            prs: prs.cloned().unwrap_or_default(),
            changed: Vec::new(),
            began: now_ms(),
            file,
        }
    }

    /// Lets everything go when it was read as another account.
    pub fn read_as(&mut self, me: &str) {
        if self.me != me {
            self.me = me.to_owned();
            (self.may_merge, self.may_merge_at) = (None, 0);
            self.put_closed(None);
            self.retain(|_, _| false);
        }
    }

    /// How long ago it was asked whether I may merge, in ms.
    pub fn may_merge_age(&self) -> i64 {
        now_ms() - self.may_merge_at
    }

    /// Keeps whether I may merge, as it was just asked.
    pub fn may_merges(&mut self, may: Result<Option<bool>, ReadFailure>) {
        self.may_merge_at = if may.is_ok() { now_ms() } else { 0 };
        self.may_merge = may.unwrap_or_default();
    }

    /// The closed ones as the list last said, none when that is `limit` ms ago.
    pub fn closed(&self, limit: i64) -> Option<Vec<Row>> {
        let at = self.closed["at"].as_i64()?;
        let rows = self.closed.get("rows").filter(|_| now_ms() - at < limit)?;
        serde_json::from_value(rows.clone()).ok()
    }

    /// Keeps the list of the closed ones; none has it asked again.
    pub fn put_closed(&mut self, rows: Option<&[Row]>) {
        self.closed = rows.map_or(Value::Null, |rows| json!({"at": now_ms(), "rows": rows}));
        self.closed_moved = true;
    }

    /// The numbers of those that were in `state`, in twg's word.
    pub fn numbers(&self, state: &str) -> Vec<String> {
        let some = self.prs.iter().filter(|(_, e)| e["raw"]["state"] == state);
        some.map(|(n, _)| n.clone()).collect()
    }

    pub fn has(&self, n: &str) -> bool {
        self.prs.contains_key(n)
    }

    /// Pull request `n` as it was read, with its size and conflict; none for one that is not kept.
    pub fn pr(&self, n: &str) -> Option<Pr> {
        let entry = self.prs.get(n)?;
        let mut pr = crate::prs::list::bitbucket::facts(&entry["raw"], &self.me)?;
        let size = entry["size"].as_array();
        pr.facts.size = std::array::from_fn(|i| size?.get(i)?.as_u64());
        pr.facts.conflict = entry["conflict"].as_bool();
        pr.facts.may_merge = self.may_merge;
        Some(pr)
    }

    /// How long ago `n` was read, in ms, when the list still says `seen` of it.
    pub fn age(&self, n: &str, seen: &Value) -> Option<i64> {
        let entry = self.prs.get(n)?;
        let same = entry["seen"] == *seen && !seen[0].is_null() && !seen[1].is_null();
        let at = entry["at"].as_i64().filter(|_| same)?;
        Some(now_ms() - at)
    }

    /// Whether the size of `n` and its conflicts are to be asked for: once after each read, also when they
    /// do not answer, the size only when it is not known at this head, and conflicts only of an open one.
    pub fn lacks(&self, n: &str) -> (bool, bool) {
        let entry = &self.prs[n];
        let due = entry["asked"] != true;
        let open = entry["raw"]["state"] == "OPEN";
        (due && entry["size"].is_null(), due && open)
    }

    /// Keeps `raw` as pull request `n`; one read in part is asked again at the next look.
    pub fn put(&mut self, n: &str, seen: &Value, raw: &Value, whole: bool) {
        let old = self.prs.get(n).unwrap_or(&Value::Null);
        let same_head = head_of(raw).is_some() && head_of(raw) == head_of(&old["raw"]);
        let at = if whole { now_ms() } else { 0 };
        let size = old["size"].clone();
        let entry = json!({"at": at, "seen": seen, "raw": without_words(raw),
            "size": if same_head { size } else { Value::Null }, "conflict": old["conflict"]});
        self.set(n, entry);
    }

    /// Keeps the size of `n` and whether it conflicts, as far as they are given; `asked` once both were.
    pub fn put_own(
        &mut self,
        n: &str,
        size: Option<[Option<u64>; 3]>,
        conflict: Option<bool>,
        asked: bool,
    ) {
        let mut entry = self.prs[n].clone();
        if let Some(size) = size {
            entry["size"] = json!(size);
        }
        // Cut short, what was known of the conflicts stays.
        if asked || conflict.is_some() {
            entry["conflict"] = json!(conflict);
        }
        entry["asked"] = json!(asked);
        self.set(n, entry);
    }

    fn set(&mut self, n: &str, entry: Value) {
        self.prs.insert(n.to_owned(), entry);
        self.changed.push(n.to_owned());
    }

    /// Lets go of each one that `stays`, given its number and state, does not hold.
    pub fn retain(&mut self, stays: impl Fn(&str, &Value) -> bool) {
        let changed = &mut self.changed;
        self.prs.retain(|n, entry| {
            let stay = stays(n, &entry["raw"]["state"]);
            if !stay {
                changed.push(n.clone());
            }
            stay
        });
    }

    /// Writes what changed. One that does not write is read again at the next look.
    pub fn save(&mut self) {
        let changed = std::mem::take(&mut self.changed);
        change_object(&self.file, |all| {
            all.insert("me".into(), json!(self.me));
            all.insert("mayMerge".into(), json!(self.may_merge));
            all.insert("mayMergeAt".into(), json!(self.may_merge_at));
            if self.closed_moved {
                all.insert("closed".into(), self.closed.clone());
            }
            let prs = all.entry("prs").or_insert_with(|| json!({}));
            let prs = prs.as_object_mut()?;
            for n in changed {
                match self.prs.get(&n) {
                    // An act came in between, so this may be from before it.
                    Some(_)
                        if prs.get(&n).and_then(|e| e["acted"].as_i64()) >= Some(self.began) =>
                    {
                        None
                    }
                    Some(entry) => prs.insert(n, entry.clone()),
                    None => prs.shift_remove(&n),
                };
            }
            Some(())
        });
    }
}

/// `raw` with what a row is made of alone: its title, and no one's other words.
fn without_words(raw: &Value) -> Value {
    const PR: [&str; 14] = [
        "id",
        "title",
        "state",
        "draft",
        "updated_on",
        "source",
        "destination",
        "author",
        "reviewers",
        "participants",
        "_comments",
        "_commits",
        "_statuses",
        "_failures",
    ];
    const COMMENT: [&str; 7] = [
        "id",
        "parent",
        "user",
        "created_on",
        "deleted",
        "pending",
        "resolution",
    ];
    let mut pr = only(raw, &PR);
    let each = |key: &str| raw[key].as_array().into_iter().flatten();
    pr["_commits"] = each("_commits").map(|c| only(c, &["date"])).collect();
    let comments = each("_comments").map(|c| {
        let mut kept = only(c, &COMMENT);
        kept["content"] = json!({"raw": ""});
        if c["inline"].is_object() {
            kept["inline"] = only(&c["inline"], &["path", "to"]);
        }
        kept
    });
    pr["_comments"] = comments.collect();
    drop_links(&mut pr);
    pr["links"] = json!({"html": raw["links"]["html"]});
    pr
}

/// The `keys` of the object `v` alone.
fn only(v: &Value, keys: &[&str]) -> Value {
    let all = v.as_object().into_iter().flatten();
    let some = all.filter(|(key, _)| keys.contains(&key.as_str()));
    Value::Object(some.map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// Half of what twg says of a person or a commit is links to them.
fn drop_links(v: &mut Value) {
    match v {
        Value::Object(all) => {
            all.shift_remove("links");
            all.values_mut().for_each(drop_links);
        }
        Value::Array(all) => all.iter_mut().for_each(drop_links),
        _ => {}
    }
}
