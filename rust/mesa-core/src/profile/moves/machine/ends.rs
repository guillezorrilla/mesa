//! A move to a machine taken back: it removes there only what the move brought and nobody changed since,
//! whole units, those that need others first, and says what it left.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::there::There;
use super::vault;
use super::wire::{Ask, Gone, Left, Seen};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::store;
use crate::profile::moves::ends::ended;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::journal::{self, End, Journal, On};
use crate::profile::moves::shelves::lists::List;
use crate::profile::moves::side::Side;

/// The move to the machine `name`, or that there is none.
pub(super) fn found(from: &Side, name: &str) -> Result<Journal, Failure> {
    Journal::to_machine(from, name)?.ok_or_else(|| {
        Failure::new(
            "not_found",
            format!("nothing of this Mac was moved to {name}"),
        )
    })
}

/// Whether the machine is another one than `journal` went to, under the same name: nothing of it is there.
/// Nothing is placed before there is a profile.
pub(super) fn made_again(journal: &Journal, seen: &Seen) -> bool {
    let marked = journal.machine.as_ref().is_some_and(|own| own.marked);
    seen.vault.is_none() || marked && !seen.came
}

/// What the person should know of the ones that are `on` on another machine than the one that answers: Mesa
/// cannot see whether that one still runs them.
pub(super) fn elsewhere(on: Option<&On>) -> Vec<Value> {
    let row = |kind: &str, name: &String| {
        let why = "it was turned on on another machine of this name, and is paused on this Mac. If that one still runs, turn it off there before you turn it on here";
        json!({"key": format!("{kind}:{name}"), "title": name, "why": why})
    };
    let all = on.into_iter().flat_map(|on| {
        let bots = on.bots.iter().map(move |name| row("bot", name));
        bots.chain(
            on.automations
                .iter()
                .map(move |name| row("automation", name)),
        )
    });
    all.collect()
}

/// Refuses to go on with a move whose undo was cut off.
pub(super) fn not_undoing(journal: &Journal, name: &str) -> Result<(), Failure> {
    match &journal.machine {
        Some(own) if own.undoing => Err(Failure::usage(format!(
            "taking this move back was cut off: run mesa machines moves undo {name} again first"
        ))),
        _ => Ok(()),
    }
}

/// `units` in an order where each comes before the ones it needs.
fn ordered(units: BTreeSet<&str>, needs: &BTreeMap<String, Vec<String>>) -> Vec<String> {
    let mut left = units;
    let mut all = Vec::new();
    while !left.is_empty() {
        let needed: BTreeSet<&str> = left
            .iter()
            .filter_map(|unit| needs.get(*unit))
            .flatten()
            .map(String::as_str)
            .collect();
        let free: Vec<&str> = left
            .iter()
            .copied()
            .filter(|unit| !needed.contains(unit))
            .collect();
        // A circle, which nothing makes, ends too.
        let free = if free.is_empty() {
            left.iter().copied().collect()
        } else {
            free
        };
        for unit in free {
            left.remove(unit);
            all.push(unit.to_owned());
        }
    }
    all
}

pub(super) fn undo(call: &Call, name: &str) -> Result<Value, Failure> {
    let from = Side::here(call)?;
    let machine = store::find(name)?;
    let done = journal::alone(&from, || {
        let mut journal = found(&from, name)?;
        let own = journal.machine.clone().unwrap_or_default();
        let mut there = There::open(&machine)?;
        let seen = there.ask(&Ask::Look {
            folders: Vec::new(),
            id: Some(journal.id.clone()),
        })?;
        let mut others = Vec::new();
        if made_again(&journal, &seen) {
            journal.kept.clear();
            others = elsewhere(own.on.as_ref());
        }
        let mut units: BTreeMap<&str, Vec<(Shelf, Vec<String>)>> = BTreeMap::new();
        for kept in journal.kept.iter().filter(|k| k.ours) {
            // A later run that was cut off did not get to all of them.
            let came = [std::slice::from_ref(&kept.becomes), &kept.over].concat();
            let item = (kept.shelf.clone(), came);
            units.entry(&kept.unit).or_default().push(item);
        }
        // A file the person took along is part of its project, which stays whole.
        let files: Vec<&str> = units.keys().copied().collect();
        for file in files.into_iter().filter(|unit| unit.starts_with("file:")) {
            let of = own.needs.get(file).and_then(|needs| needs.first());
            if let Some(of) = of.filter(|of| units.contains_key(of.as_str())) {
                let items = units.remove(file).unwrap_or_default();
                units.entry(of).or_default().extend(items);
            }
        }
        let titles: BTreeMap<&str, &str> = journal
            .kept
            .iter()
            .map(|k| (k.unit.as_str(), k.title.as_str()))
            .collect();
        let title = |unit: &str| titles.get(unit).copied().unwrap_or(unit).to_owned();
        let mut undoing = journal.clone();
        let (mut removed, mut stays) = (0, Vec::new());
        let mut kept: Vec<String> = Vec::new();
        let mut notes: Option<Vec<Shelf>> = None;
        if let Some(own) = &mut undoing.machine {
            own.undoing = true;
            undoing.save(&from)?;
        }
        for unit in ordered(units.keys().copied().collect(), &own.needs) {
            let on = |stay: &&String| {
                own.needs
                    .get(*stay)
                    .is_some_and(|needs| needs.contains(&unit))
            };
            let why = match kept.iter().find(on) {
                Some(stay) => Some(format!("\"{}\" stays, and needs it", title(stay))),
                None => {
                    let gone = Gone {
                        items: units.remove(unit.as_str()).unwrap_or_default(),
                        folders: own.folders.get(&unit).cloned().unwrap_or_default(),
                        each: unit == vault::UNIT,
                        unit: unit.clone(),
                    };
                    let left: Left = there.ask(&Ask::Remove(gone))?;
                    removed += usize::from(left.removed);
                    if unit == vault::UNIT {
                        notes = Some(left.stays);
                    }
                    left.why.map(|why| crate::machines::link::plain(&why))
                }
            };
            if let Some(why) = why {
                stays.push(json!({"key": unit, "title": title(&unit), "why": why}));
                kept.push(unit);
            }
        }
        drop(titles);
        // One that stays, as a person changed it there, is not left on: it may be turned on again here. Nor is
        // one the machine had as it is here. A bot's own Automations are part of its unit.
        let entry = |list, name: &str| Shelf::List(list, name.to_lowercase());
        let stays_there = |list, name: &str| {
            let shelf = entry(list, name);
            let mut all = journal.kept.iter();
            all.any(|k| k.shelf == shelf && (!k.ours || kept.contains(&k.unit)))
        };
        let mut left = own.on.clone().unwrap_or_default();
        left.bots.retain(|name| stays_there(List::Bots, name));
        left.automations
            .retain(|name| stays_there(List::Automations, name));
        // What went can be copied again later.
        journal.kept.retain(|k| {
            let of = own.needs.get(&k.unit).and_then(|needs| needs.first());
            let of = of.filter(|_| k.unit.starts_with("file:"));
            kept.contains(&k.unit) || of.is_some_and(|of| kept.contains(of))
        });
        for (off, names) in [
            (["bots", "pause"], &left.bots),
            (["automations", "disable"], &left.automations),
        ] {
            for name in names {
                let said = there.run(&[off[0], off[1], "--", name], String::new())?;
                // One that was removed there is off.
                let gone = said["items"][0]["error"]["code"] == "not_found";
                if let Some(why) = super::start::refused(&said).filter(|_| !gone) {
                    let why = crate::machines::link::plain(&why);
                    let message = format!("{name} may still be on on {}: {why}", machine.name);
                    return Err(Failure::internal(message));
                }
            }
        }
        if let Some(own) = &mut journal.machine {
            own.undoing = false;
            // What went is not to be started there again.
            own.waits.bots.retain(|name| left.bots.contains(name));
            own.waits
                .automations
                .retain(|name| left.automations.contains(name));
            own.on = own.on.take().map(|_| left);
            own.starts
                .retain(|(shelf, _)| journal.kept.iter().any(|k| k.shelf == *shelf));
        }
        // A new vault's own notes are in the place of those that went.
        if let Some(notes) = notes {
            if let Some(own) = &mut journal.machine {
                own.fills = true;
            }
            journal
                .kept
                .retain(|k| k.unit != vault::UNIT || notes.contains(&k.shelf));
        }
        let mut data = ended((removed, stays), journal, &from, End::Undo)?;
        if let Some(stays) = data["stays"].as_array_mut() {
            stays.extend(others);
        }
        // They were paused when the person went over: nothing starts by itself.
        let on = own.on.unwrap_or_default();
        data["paused"] = json!({"bots": on.bots, "automations": on.automations});
        Ok(data)
    })?;
    crate::machines::command::note(call, "machine.move_undone", &machine);
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_needs_another_unit_goes_before_it() {
        let needs = |unit: &str, all: &[&str]| {
            (
                unit.to_owned(),
                all.iter().map(|n| (*n).to_owned()).collect(),
            )
        };
        let needs = [
            needs("session:b", &["project:a", "worktree:c"]),
            needs("worktree:c", &["project:a"]),
        ];
        let units = ["project:a", "session:b", "worktree:c"].into();
        assert_eq!(
            ordered(units, &needs.into()),
            ["session:b", "worktree:c", "project:a"]
        );
    }
}
