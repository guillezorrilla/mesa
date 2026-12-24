//! The usage readings of the sessions that move: a session's rows, sources and place in its hook log.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::{Map, Value, json};

use super::lists::{self, Entry, List};
use crate::cli::output::Failure;
use crate::profile::moves::side::Side;
use crate::usage::files;
use crate::usage::ledger::{self, Ledger, Row};

/// What an entry is known by: the ids of its rows.
pub(super) fn rows(entry: &Value) -> Value {
    let rows = entry["rows"].as_array().into_iter().flatten();
    let ids: BTreeSet<&str> = rows.filter_map(|r| r["id"].as_str()).collect();
    json!(ids)
}

fn read(side: &Side) -> Result<Ledger, Failure> {
    let file = side.path("usage");
    let read =
        ledger::read(&file).ok_or_else(|| crate::profile::fresh::unread(&files::place(&file)))?;
    Ok(read.0)
}

/// The readings of each session of `ids` that has any.
pub(in crate::profile::moves) fn of(
    side: &Side,
    ids: &BTreeSet<String>,
) -> Result<BTreeMap<String, Value>, Failure> {
    let ledger = read(side)?;
    let mut rows: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for row in ledger.rows.iter().filter(|r| ids.contains(&r.session)) {
        rows.entry(&row.session).or_default().push(json!(row));
    }
    let entry = |id: &String| {
        let sources = ledger.sources.iter();
        let sources: Map<String, Value> = sources
            .filter(|(_, source)| source["session"] == id.as_str())
            .map(|(key, source)| (key.clone(), source.clone()))
            .collect();
        let hook = ledger.hooks.get(id).cloned();
        let rows = rows.get(id.as_str()).cloned().unwrap_or_default();
        let any = !rows.is_empty() || !sources.is_empty() || hook.is_some();
        any.then(|| {
            let entry = json!({"rows": rows, "sources": sources, "hook": hook});
            (id.clone(), entry)
        })
    };
    Ok(ids.iter().filter_map(entry).collect())
}

pub(super) fn prints(side: &Side) -> Result<BTreeMap<String, String>, Failure> {
    let ledger = read(side)?;
    let mut ids: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for row in &ledger.rows {
        ids.entry(row.session.clone()).or_default().insert(&row.id);
    }
    for id in ledger.hooks.keys() {
        ids.entry(id.clone()).or_default();
    }
    for id in ledger
        .sources
        .values()
        .filter_map(|s| s["session"].as_str())
    {
        ids.entry(id.to_owned()).or_default();
    }
    let print = |ids: &BTreeSet<&str>| {
        let rows: Vec<Value> = ids.iter().map(|id| json!({"id": id})).collect();
        lists::print(List::Usage, &json!({"rows": rows}))
    };
    Ok(ids
        .iter()
        .map(|(id, rows)| (id.clone(), print(rows)))
        .collect())
}

/// Adds the readings of `new`; one the ledger has already stays as it is there.
pub(super) fn put(side: &Side, new: Vec<Entry>) -> Result<(), Failure> {
    let file = side.path("usage");
    let seen =
        ledger::read(&file).ok_or_else(|| crate::profile::fresh::unread(&files::place(&file)))?;
    let there: HashSet<&str> = seen.0.rows.iter().map(|r| r.id.as_str()).collect();
    let (mut fresh, mut sources, mut hooks) = (Vec::new(), Map::new(), Map::new());
    let mut wanted: HashSet<String> = HashSet::new();
    for (id, mut entry, _) in new {
        let rows: Vec<Row> = serde_json::from_value(entry["rows"].take())
            .map_err(|e| Failure::internal(format!("usage of {id}: {e}")))?;
        wanted.extend(rows.iter().map(|r| r.id.clone()));
        fresh.extend(rows.into_iter().filter(|r| !there.contains(r.id.as_str())));
        if let Value::Object(own) = entry["sources"].take() {
            sources.extend(own);
        }
        if entry["hook"].is_object() {
            hooks.insert(id, entry["hook"].take());
        }
    }
    let after = ledger::add(&file, seen, fresh, sources, &hooks)
        .ok_or_else(|| crate::profile::fresh::unchanged(&file))?;
    for row in &after.rows {
        wanted.remove(&row.id);
    }
    match wanted.is_empty() {
        true => Ok(()),
        false => Err(Failure::internal("usage readings are missing in the copy")),
    }
}

pub(super) fn take(side: &Side, gone: &[(String, String)]) -> Result<(), Failure> {
    let there = prints(side)?;
    let gone: HashSet<&str> = gone
        .iter()
        .filter(|(id, was)| there.get(id) == Some(was))
        .map(|(id, _)| id.as_str())
        .collect();
    let file = side.path("usage");
    ledger::remove(&file, &|id| gone.contains(id))
        .ok_or_else(|| crate::profile::fresh::unchanged(&file))
}
