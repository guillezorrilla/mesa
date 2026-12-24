//! What arrives, put in its place there.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::parts::{aside, decoded};
use crate::cli::output::Failure;
use crate::profile::moves::copy::Shelves;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::machine::wire::Sent;
use crate::profile::moves::shelves::lists::{self, Entry, List};
use crate::profile::moves::shelves::{files, home};
use crate::profile::moves::side::Side;

/// Puts each of `items` there, unless it is there already.
pub(super) fn place(side: &Side, items: Vec<Sent>) -> Result<Value, Failure> {
    let mut shelves = Shelves::of(side);
    let mut entries: BTreeMap<List, Vec<Entry>> = BTreeMap::new();
    for sent in &items {
        let there = shelves.print(&sent.shelf)?;
        let merges = sent.shelf.merges();
        let over = match &there {
            Some(print) if *print == sent.becomes => continue,
            Some(print) if sent.over.contains(print) => true,
            Some(_) if !merges => return Err(files::changed(&sent.shelf)),
            _ => false,
        };
        let aside = sent.part.as_ref().map(|name| aside(side, name));
        let aside = aside.transpose()?;
        // A project's file that came in parts is put there as it is: it may be larger than the memory.
        let whole = aside
            .as_deref()
            .filter(|_| matches!(sent.shelf, Shelf::Home(_)));
        let bytes = match (&sent.data, &aside) {
            (Some(data), _) => decoded(data)?,
            (_, Some(path)) if whole.is_none() => std::fs::read(path)
                .map_err(|e| Failure::internal(format!("cannot read {}: {e}", path.display())))?,
            _ => Vec::new(),
        };
        if let Shelf::List(list, key) = &sent.shelf {
            let entry =
                serde_json::from_slice(&bytes).map_err(|e| Failure::usage(e.to_string()))?;
            let own = entries.entry(*list).or_default();
            own.push((key.clone(), entry, there.filter(|_| over)));
            continue;
        }
        let plain = !sent.becomes.starts_with(home::LINK) && sent.becomes != home::FOLDER;
        let print = sent.becomes.trim_end_matches(home::RUNS);
        let came = match whole {
            Some(path) => files::hashed(path)?,
            None => crate::shared::hash::sha256(&bytes),
        };
        if plain && came != print {
            if let Some(path) = &aside {
                let _ = std::fs::remove_file(path);
            }
            let message = format!("{} did not arrive as it was sent", sent.shelf.shown());
            return Err(Failure::internal(message));
        }
        match &sent.shelf {
            Shelf::Home(_) => {
                let body = whole.map_or(home::Body::Bytes(&bytes), home::Body::File);
                home::lay(side, &sent.shelf, &sent.becomes, body, over)?;
            }
            shelf => files::put(side, shelf, &bytes, 0o600, None, over)?,
        }
        if let Some(path) = aside {
            let _ = std::fs::remove_file(path);
        }
    }
    for (list, entries) in entries {
        lists::put(side, list, entries)?;
    }
    Ok(json!(items.len()))
}
