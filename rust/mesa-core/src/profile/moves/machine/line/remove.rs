//! A unit taken away there again, as far as it is as it came.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::parts::swept;
use crate::audit::records::moved::{self, Moved};
use crate::cli::output::Failure;
use crate::profile::context;
use crate::profile::moves::copy::Shelves;
use crate::profile::moves::ends::working;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::key::Key;
use crate::profile::moves::machine::in_git::{looked_at, passing};
use crate::profile::moves::machine::vault;
use crate::profile::moves::machine::wire::{Gone, Left};
use crate::profile::moves::machine::words::some;
use crate::profile::moves::shelves::lists::{self, List};
use crate::profile::moves::shelves::{files, home};
use crate::profile::moves::side::Side;

pub(super) fn remove(side: &Side, gone: &Gone) -> Result<Left, Failure> {
    swept(side);
    let mut shelves = Shelves::of(side);
    let mut goes: Vec<(&Shelf, String)> = Vec::new();
    let (mut stays, mut kept): (Vec<String>, Vec<Shelf>) = (Vec::new(), Vec::new());
    for (shelf, came) in &gone.items {
        let Some(print) = shelves.print(shelf)? else {
            continue;
        };
        match came.contains(&print) || looked_at(shelf) {
            true => goes.push((shelf, print)),
            false => {
                stays.push(shelf.shown());
                kept.push(shelf.clone());
            }
        }
    }
    let why = match (gone.each, stays.first()) {
        (true, Some(_)) => Some(format!(
            "{} of its files changed there: {}",
            stays.len(),
            some(&stays)
        )),
        // The name of its record says nothing to a person.
        (false, Some(_)) if gone.unit.kind() == "session" => {
            Some("it went on or changed there since".to_owned())
        }
        (false, Some(first)) => Some(format!("{first} changed there since")),
        (_, None) => added(gone).or_else(|| used(side, &gone.unit)),
    };
    if why.is_some() && !gone.each {
        return Ok(Left {
            stays: Vec::new(),
            removed: false,
            why,
        });
    }
    let mut entries: BTreeMap<List, Vec<(String, String)>> = BTreeMap::new();
    // What is in a folder goes before it.
    goes.sort_by(|a, b| b.0.cmp(a.0));
    for (shelf, came) in &goes {
        match shelf {
            Shelf::List(list, key) => {
                let own = entries.entry(*list).or_default();
                own.push((key.clone(), came.clone()));
            }
            // One with something in it stays.
            shelf if came == home::FOLDER => {
                let _ = std::fs::remove_dir(files::path(side, shelf)?);
            }
            shelf => files::remove(side, shelf)?,
        }
    }
    for (list, entries) in entries {
        lists::take(side, list, &entries)?;
    }
    for folder in &gone.folders {
        let _ = std::fs::remove_dir(files::path(side, &Shelf::Home(folder.clone()))?);
    }
    if let Some(id) = gone.unit.of("session") {
        let sessions = [(id.to_owned(), String::new())].into();
        let receipts = BTreeSet::new();
        moved::forget(&side.call, &Moved { sessions, receipts })?;
    }
    if vault::is(&gone.unit) {
        vault::emptied(side, why.is_none())?;
    }
    Ok(Left {
        stays: kept,
        removed: !goes.is_empty(),
        why,
    })
}

/// A file in the unit's folders that did not come with it.
fn added(gone: &Gone) -> Option<String> {
    let came: BTreeSet<&str> = gone
        .items
        .iter()
        .filter_map(|(shelf, _)| match shelf {
            Shelf::Home(path) => Some(path.as_str()),
            _ => None,
        })
        .collect();
    let home = PathBuf::from(context::home());
    let mut left: Vec<String> = gone.folders.clone();
    while let Some(folder) = left.pop() {
        for entry in std::fs::read_dir(home.join(&folder)).into_iter().flatten() {
            let Ok(entry) = entry else { continue };
            let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                left.push(path);
            } else if !came.contains(path.as_str()) && !passing(&path) {
                return Some(format!("~/{path} is new there"));
            }
        }
    }
    None
}

/// Why `unit` is not to be removed though it is as it came: something there is on it.
fn used(side: &Side, unit: &Key) -> Option<String> {
    let Some(name) = unit.of("project") else {
        return working(side, unit);
    };
    let (records, _) = crate::profile::moves::kinds::sessions::records(side).ok()?;
    let on = records.iter().any(|r| {
        crate::receipts::record_scope::session_projects(r)
            .iter()
            .any(|p| p == name)
    });
    on.then(|| "it has sessions there".to_owned())
}
