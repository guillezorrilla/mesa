//! The lines of a vault's index.md that link the notes that move.

use std::collections::BTreeMap;
use std::io::ErrorKind;

use serde_json::{Value, json};

use super::lists::Entry;
use super::side::Side;
use crate::cli::output::Failure;
use crate::vault::links::{Resolution, index, resolve_links};

const FILE: &str = "index.md";

pub(super) fn text(side: &Side) -> Result<String, Failure> {
    let file = side.vault.join(FILE);
    match std::fs::read_to_string(&file) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(_) => Err(crate::profile::fresh::unread(&file)),
        Ok(text) => Ok(text),
    }
}

/// Every file of the vault, by its path.
pub(super) fn paths(side: &Side) -> Result<Vec<String>, Failure> {
    let items = super::notes::inventory(side)?;
    let path = |i: &serde_json::Map<String, Value>| i["path"].as_str().map(str::to_owned);
    Ok(items.iter().filter_map(path).collect())
}

/// The lines that begin with a link to each note.
pub(super) fn by_note(side: &Side) -> Result<BTreeMap<String, Vec<String>>, Failure> {
    let paths = paths(side)?;
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    let known = index(&paths);
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in text(side)?.lines().filter(|l| l.contains('[')) {
        let links = resolve_links(&known, FILE, line).unwrap_or_default();
        if let Some(Resolution::Resolved(path)) = links.first().map(|l| &l.resolution) {
            found.entry(path.clone()).or_default().push(line.to_owned());
        }
    }
    Ok(found)
}

/// Every line, each its own key.
pub(super) fn lines(side: &Side) -> Result<BTreeMap<String, Value>, Failure> {
    let text = text(side)?;
    Ok(text.lines().map(|l| (l.to_owned(), json!(l))).collect())
}

fn change(side: &Side, change: impl FnOnce(String) -> String) -> Result<(), Failure> {
    crate::shared::locked::with_vault_lock(&side.vault, || {
        let before = text(side)?;
        let after = change(before.clone());
        if after == before {
            return Ok(());
        }
        crate::shared::state::written(&side.vault.join(FILE), after.as_bytes(), 0o644)
    })?
}

/// Adds the lines that are not there.
pub(super) fn put(side: &Side, new: &[Entry]) -> Result<(), Failure> {
    change(side, |mut text| {
        for (line, ..) in new {
            if text.lines().any(|there| there == line) {
                continue;
            }
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(line);
            text.push('\n');
        }
        text
    })
}

pub(super) fn take(side: &Side, gone: &[(String, String)]) -> Result<(), Failure> {
    let goes = |line: &str| {
        gone.iter()
            .any(|(key, _)| key == line.trim_end_matches('\n'))
    };
    change(side, |text| {
        text.split_inclusive('\n').filter(|l| !goes(l)).collect()
    })
}
