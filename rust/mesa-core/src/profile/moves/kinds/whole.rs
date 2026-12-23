//! The rest of the vault, when the person takes all of it along: every file that is of none of the chosen
//! projects, as it is. The old vault stays, so these are only ever copied.

use std::collections::BTreeSet;

use serde_json::json;

use crate::cli::output::Failure;
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::shelves::index;
use crate::profile::moves::shelves::lists::List;
use crate::profile::moves::sort::{Look, Sorted, Verdict};

/// Those every vault has its own of.
const OWN: [&str; 2] = ["AGENTS.md", "log.md"];
const INDEX: &str = "index.md";

pub(in crate::profile::moves) fn sort(look: &Look, sorted: &mut Sorted) -> Result<(), Failure> {
    let clashing = sorted.clashes.iter().map(|(unit, _)| unit);
    let items = sorted.goes.iter().chain(clashing).flat_map(|u| &u.items);
    let known: BTreeSet<Shelf> = items.map(|item| item.shelf.clone()).collect();
    for item in look.items {
        let text = |key: &str| item.get(key).and_then(|v| v.as_str());
        let path = text("path").unwrap_or_default();
        let shelf = Shelf::Vault(path.to_owned());
        if OWN.contains(&path) || path == INDEX || known.contains(&shelf) {
            continue;
        }
        if let Some(why) = text("unavailable") {
            if !sorted.stays.iter().any(|(unit, _)| unit.id == path) {
                let unit = Unit::new("vault", path, path);
                sorted.put(look, unit, Verdict::Stays(format!("it is {why}")));
            }
            continue;
        }
        sorted.stays.retain(|(unit, _)| unit.id != path);
        // One the target wrote when it used this vault counts as a record that came: it is held.
        let theirs = crate::receipts::store::read(&look.from.vault, path)
            .filter(|_| path.starts_with("receipts/"))
            .filter(|r| r.fields.get("profile").and_then(|p| p.as_str()) == Some(&look.to.name));
        let mut unit = match &theirs {
            Some(receipt) => super::receipts::unit(receipt),
            None => Unit::new("vault", path, path),
        };
        unit.file(look.from, shelf, None)?;
        sorted.put(look, unit, Verdict::Goes);
    }
    let mut unit = Unit::new("vault", INDEX, INDEX);
    for line in index::text(look.from)?.lines().filter(|l| !l.is_empty()) {
        unit.entry(List::Index, line, &json!(line), &json!(line));
    }
    sorted.put(look, unit, Verdict::Goes);
    let message = "AGENTS.md, log.md, hidden folders such as .obsidian and empty folders stay: each vault has its own";
    sorted.notes.push(message.into());
    Ok(())
}
