//! The session that goes on for one that was handed off or resumed, and so who a child's parent is now.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// familyOf's `next`: the session that continues each one, a resume or a handoff.
fn continuations(records: &[Value]) -> HashMap<String, String> {
    let s = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned);
    let mut next: HashMap<String, String> = HashMap::new();
    for r in records {
        if let Some(from) = s(r, "handoffFrom") {
            next.entry(from)
                .or_insert_with(|| s(r, "id").unwrap_or_default());
        }
        if let Some(from) = s(r, "resumedFrom") {
            next.insert(from, s(r, "id").unwrap_or_default());
        }
    }
    for r in records {
        if let Some(by) = s(r, "resumedBy") {
            next.insert(s(r, "id").unwrap_or_default(), by);
        }
    }
    next
}

/// familyOf's `newest`: the newest session continuing `id`, `id` itself when none does.
fn newest(next: &HashMap<String, String>, id: &str) -> String {
    let mut seen = HashSet::new();
    let mut at = id.to_owned();
    while let Some(to) = next.get(&at) {
        if seen.contains(to) {
            break;
        }
        seen.insert(at.clone());
        at = to.clone();
    }
    at
}

/// `familyOf(records)({id, parent})` for a link that is no record (a gate report's): the newest
/// session continuing `parent`, unless that is `id`.
pub fn successor(records: &[Value], id: &str, parent: &str) -> Option<String> {
    let now = newest(&continuations(records), parent);
    (!parent.is_empty() && now != id).then_some(now)
}

/// Whose tasks session `id` coordinates: its own, and those of each session it goes on for.
pub struct Coordinates {
    id: String,
    next: HashMap<String, String>,
}

impl Coordinates {
    pub fn of(call: &Call, id: &str) -> Result<Self, Failure> {
        let sessions = crate::profile::context::path_of(call, "sessions");
        let dir = Path::new(&sessions);
        let records: Vec<Value> = crate::sessions::record::store::readable(dir)
            .ok_or_else(|| crate::profile::fresh::unlisted(dir))?
            .into_iter()
            .map(Value::Object)
            .collect();
        Ok(Self {
            id: id.to_owned(),
            next: continuations(&records),
        })
    }

    pub fn task(&self, task: &Value) -> bool {
        let planner = task["coordinator"].as_str().unwrap_or_default();
        !planner.is_empty() && (planner == self.id || newest(&self.next, planner) == self.id)
    }
}

/// Where session `id` reports now, by `parents_now`: `None` for no parent.
pub fn parent_now(records: &[Value], id: &str) -> Option<String> {
    parents_now(records)
        .into_iter()
        .find(|(of, _)| of == id)
        .and_then(|(_, now)| now)
}

/// withParentsNow over every record: each child's id and where it reports now.
pub fn parents_now(records: &[Value]) -> Vec<(String, Option<String>)> {
    let s = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned);
    let next = continuations(records);
    let by_id: HashMap<String, &Value> = records
        .iter()
        .map(|r| (s(r, "id").unwrap_or_default(), r))
        .collect();
    let newest = |id: &str| newest(&next, id);
    records
        .iter()
        .filter(|r| r.get("parent").is_some())
        .map(|r| {
            let id = s(r, "id").unwrap_or_default();
            let mut seen: HashSet<String> = HashSet::from([id.clone()]);
            let mut from = r;
            let mut parent = s(r, "parent");
            while let Some(p) = parent.clone() {
                if Some(&p) != s(from, "handoffFrom").as_ref() || seen.contains(&p) {
                    break;
                }
                let Some(up) = by_id.get(&p) else { break };
                seen.insert(p);
                from = up;
                parent = s(up, "parent");
            }
            let now = parent.map(|p| newest(&p));
            (id, now.filter(|n| !seen.contains(n)))
        })
        .collect()
}
