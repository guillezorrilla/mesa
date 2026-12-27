//! The usage ledger: every reading of every session, with the stamps of what was read, in the files of
//! files.rs. It holds hundreds of thousands of rows, so a row is typed, never a JSON tree: one tree
//! a row took gigabytes.

use std::collections::{BTreeSet, HashMap};
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value, json};

use super::files::{self, month};
pub use super::files::{Seen, read};
use crate::shared::formats::js_json::number;

/// One reading: what an agent said a message or turn charged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Row {
    pub id: String,
    pub session: String,
    pub agent: String,
    pub native_session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub at: String,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<String>,
    pub tokens: Tokens,
    pub price_version: Option<String>,
    #[serde(serialize_with = "as_js")]
    pub estimated_cost_usd: Option<f64>,
    /// Who the Managed config said it was for when it was first read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
}

/// A reading's tokens, each unknown when its agent did not say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tokens {
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
    #[serde(rename = "cacheWrite5m")]
    pub cache_write_5m: Option<u64>,
    #[serde(rename = "cacheWrite1h")]
    pub cache_write_1h: Option<u64>,
}

/// A number as JavaScript prints it: 5, not 5.0.
fn as_js<S: Serializer>(n: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    n.map(number).serialize(s)
}

impl Row {
    pub(crate) fn valid(&self) -> bool {
        ["claude", "codex", "antigravity"].contains(&self.agent.as_str())
            && [
                "claude-transcript",
                "codex-rollout",
                "antigravity-transcript",
            ]
            .contains(&self.source.as_str())
            && crate::shared::formats::schema::iso_datetime(&self.at)
            && self.estimated_cost_usd.is_none_or(|n| n >= 0.0)
    }
}

/// The rows, each read source's stamp and each session's place in its hook log.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ledger {
    pub rows: Vec<Row>,
    pub sources: Map<String, Value>,
    #[serde(default)]
    pub hooks: Map<String, Value>,
}

/// `fresh` rows, `sources` and `hooks` merged into the ledger in `file` and written, over what
/// another process added since `ledger` was read.
pub fn add(
    file: &Path,
    read: (Ledger, Seen),
    fresh: Vec<Row>,
    sources: Map<String, Value>,
    hooks: &Map<String, Value>,
) -> Option<Ledger> {
    let (ledger, saved) = added(file, read, fresh, sources, hooks, 400)?;
    saved.then_some(ledger)
}

/// `add` for what is only shown: while another process writes the ledger this one does not wait to
/// do the same, and the fresh rows are read again the next time.
pub fn refresh(
    file: &Path,
    read: (Ledger, Seen),
    fresh: Vec<Row>,
    sources: Map<String, Value>,
    hooks: &Map<String, Value>,
) -> Option<Ledger> {
    Some(added(file, read, fresh, sources, hooks, 0)?.0)
}

/// The ledger with what is new, and whether it is in `file`: not when another process still held it
/// after `tries` pauses.
fn added(
    file: &Path,
    (ledger, seen): (Ledger, Seen),
    fresh: Vec<Row>,
    sources: Map<String, Value>,
    hooks: &Map<String, Value>,
    tries: u32,
) -> Option<(Ledger, bool)> {
    if !fresh.iter().all(Row::valid) {
        return None;
    }
    let same = !seen.unfinished()
        && fresh.is_empty()
        && sources.is_empty()
        && hooks
            .iter()
            .all(|(id, hook)| ledger.hooks.get(id) == Some(hook));
    if same {
        return Some((ledger, true));
    }
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(file.parent()?)
        .ok()?;
    let Ok(_lock) = crate::shared::state::Lock::wait_file(file, tries)? else {
        let shown = merge(ledger, fresh, sources, hooks, &mut BTreeSet::new())?;
        return Some((shown, false));
    };
    let (ledger, seen) = if files::seen(file) == seen.files {
        (ledger, seen)
    } else {
        drop(ledger);
        read(file)?
    };
    // What was cut off first, so that nothing new is mistaken for a part of it.
    if seen.unfinished() {
        files::save(file, &ledger, &seen.stale, &seen.removing)?;
    }
    let times: HashMap<&str, &str> = fresh.iter().map(|r| (&*r.id, month(r))).collect();
    let goes = |row: &&Row| times.get(&*row.id).is_some_and(|now| *now != month(row));
    let moved: Vec<Row> = ledger.rows.iter().filter(goes).cloned().collect();
    let mut months = BTreeSet::new();
    let mut next = merge(ledger, fresh, sources, hooks, &mut months)?;
    if !moved.is_empty() {
        files::save_moved(file, &mut next, moved)?;
    }
    files::save(file, &next, &months, &BTreeSet::new())?;
    Some((next, true))
}

/// Everything of the sessions that `gone` names taken out of the ledger in `file`.
pub(crate) fn remove(file: &Path, gone: &dyn Fn(&str) -> bool) -> Option<()> {
    if !file.exists() && !files::folder(file).exists() {
        return Some(());
    }
    let _lock = crate::shared::state::Lock::take_file(file)?;
    let (mut ledger, seen) = read(file)?;
    let mut months = seen.stale.clone();
    let mut removing = without(&mut ledger, gone, &mut months);
    if removing.is_empty() && !seen.unfinished() {
        return Some(());
    }
    removing.extend(seen.removing);
    files::save(file, &ledger, &months, &removing)
}

/// Takes the sessions that `gone` names out of `ledger`: which those were, their months in `months`.
pub(super) fn without(
    ledger: &mut Ledger,
    gone: &dyn Fn(&str) -> bool,
    months: &mut BTreeSet<String>,
) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut stays = |id: &str| {
        let goes = gone(id);
        if goes && !found.contains(id) {
            found.insert(id.to_owned());
        }
        !goes
    };
    ledger.rows.retain(|row| {
        let stays = stays(&row.session);
        if !stays {
            mark(months, row);
        }
        stays
    });
    ledger
        .sources
        .retain(|_, source| source["session"].as_str().is_none_or(&mut stays));
    ledger.hooks.retain(|id, _| stays(id));
    found
}

/// Adds the month of `row` to `months`.
fn mark(months: &mut BTreeSet<String>, row: &Row) {
    if !months.contains(month(row)) {
        months.insert(month(row).to_owned());
    }
}

pub(super) fn sort(rows: &mut [Row]) {
    let cmp = crate::shared::text::collate::locale_cmp;
    rows.sort_by(|a, b| cmp(&a.at, &b.at).then_with(|| cmp(&a.id, &b.id)));
}

/// Fresh rows over the ledger's by id, sorted by time then id; sources and hook stamps over the old.
/// The months in which a row is new, changed or gone are added to `months`.
pub(super) fn merge(
    mut ledger: Ledger,
    fresh: Vec<Row>,
    sources: Map<String, Value>,
    hooks: &Map<String, Value>,
    months: &mut BTreeSet<String>,
) -> Option<Ledger> {
    let mut new: HashMap<String, Row> = HashMap::with_capacity(fresh.len());
    for row in fresh {
        new.insert(row.id.clone(), row);
    }
    for row in &mut ledger.rows {
        if let Some(mut newer) = new.remove(&row.id) {
            (newer.org, newer.person) = (row.org.clone(), row.person.clone());
            if newer != *row {
                mark(months, row);
                mark(months, &newer);
                *row = newer;
            }
        }
    }
    for row in new.values() {
        mark(months, row);
    }
    ledger.rows.extend(new.into_values());
    sort(&mut ledger.rows);
    ledger.sources.extend(sources);
    for (id, hook) in hooks {
        let prior = ledger.hooks.get(id);
        let union = |k: &str| -> Vec<Value> {
            let mut all: Vec<Value> = Vec::new();
            for v in prior
                .and_then(|p| p[k].as_array())
                .into_iter()
                .flatten()
                .chain(hook[k].as_array().into_iter().flatten())
            {
                if !all.contains(v) {
                    all.push(v.clone());
                }
            }
            all
        };
        let offset = prior
            .and_then(|p| p["offset"].as_f64())
            .unwrap_or(0.0)
            .max(hook["offset"].as_f64()?);
        let merged = json!({"offset": number(offset), "nativeIds": union("nativeIds"), "changedIds": union("changedIds")});
        ledger.hooks.insert(id.clone(), merged);
    }
    Some(ledger)
}

/// A field of a strict object: its name and its check.
type Field<'a> = (&'a str, fn(&Value) -> bool);

/// `v` when it is an object of exactly `fields`, each passing its check.
fn strict<'a>(v: &'a Value, fields: &[Field]) -> Option<&'a Value> {
    let o = v.as_object()?;
    let whole = o.len() == fields.len()
        && fields
            .iter()
            .all(|(name, check)| o.get(*name).is_some_and(check));
    whole.then_some(v)
}

fn safe_int(v: &Value) -> bool {
    v.as_f64()
        .is_some_and(|n| n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
}

pub(super) fn source_of(v: &Value) -> Option<&Value> {
    strict(
        v,
        &[
            ("session", Value::is_string),
            ("nativeSessionId", Value::is_string),
            ("file", Value::is_string),
            ("size", safe_int),
            ("mtimeMs", Value::is_number),
            ("reader", |v| {
                safe_int(v) && v.as_f64().is_some_and(|n| n > 0.0)
            }),
        ],
    )
}

pub(crate) fn hook_of(v: &Value) -> Option<&Value> {
    let strings: fn(&Value) -> bool =
        |v| v.as_array().is_some_and(|a| a.iter().all(Value::is_string));
    strict(
        v,
        &[
            ("offset", |v| {
                safe_int(v) && v.as_f64().is_some_and(|n| n >= 0.0)
            }),
            ("nativeIds", strings),
            ("changedIds", strings),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, input: u64) -> Row {
        serde_json::from_value(json!({"id": id, "session": "s", "agent": "claude",
            "nativeSessionId": "n", "at": "2026-01-01T00:00:00Z", "source": "claude-transcript",
            "tokens": {"input": input, "output": 1, "cacheRead": 0, "cacheWrite": 0,
                "cacheWrite5m": null, "cacheWrite1h": null},
            "priceVersion": null, "estimatedCostUsd": null}))
        .unwrap()
    }

    #[test]
    fn what_another_process_added_meanwhile_stays() {
        let dir = std::env::temp_dir().join(format!(
            "mesa-ledger-{}",
            crate::shared::state::uuid().unwrap()
        ));
        let file = dir.join("usage.json");
        let none = Map::new();
        let (first, second) = (read(&file).unwrap(), read(&file).unwrap());
        add(&file, first, vec![row("a", 1)], Map::new(), &none).unwrap();
        let both = add(&file, second, vec![row("b", 2)], Map::new(), &none).unwrap();
        let ids: Vec<&str> = both.rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
        // A newer reading of the same message replaces it.
        let now = read(&file).unwrap();
        assert_eq!(now.0, both);
        let next = add(&file, now, vec![row("a", 9)], Map::new(), &none).unwrap();
        assert_eq!(next.rows.len(), 2);
        assert_eq!(next.rows[0].tokens.input, Some(9));
        // While another process writes it, a look shows its rows and a change that must last fails.
        let held = crate::shared::state::Lock::take_file(&file).unwrap();
        let before = files::seen(&file);
        let (now, again) = (read(&file).unwrap(), read(&file).unwrap());
        let shown = refresh(&file, now, vec![row("c", 3)], Map::new(), &none).unwrap();
        assert_eq!(shown.rows.len(), 3);
        assert!(add(&file, again, vec![row("c", 3)], Map::new(), &none).is_none());
        assert_eq!(files::seen(&file), before);
        drop(held);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
