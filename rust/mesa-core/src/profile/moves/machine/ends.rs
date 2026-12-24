//! A move to a machine taken back: it removes there only what the move brought and nobody changed since,
//! whole units, those that need others first, and says what it left.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::earlier::{elsewhere, found, made_again};
use super::there::There;
use super::vault;
use super::wire::{Ask, Gone, Left};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::machines::store;
use crate::profile::moves::ends::ended;
use crate::profile::moves::item::Shelf;
use crate::profile::moves::journal::{self, End, Journal, On, OnMachine};
use crate::profile::moves::key::Key;
use crate::profile::moves::side::Side;

/// `units` in an order where each comes before the ones it needs.
fn ordered(units: BTreeSet<&Key>, needs: &BTreeMap<Key, Vec<Key>>) -> Vec<Key> {
    let mut left = units;
    let mut all = Vec::new();
    while !left.is_empty() {
        let needed: BTreeSet<&Key> = left
            .iter()
            .filter_map(|unit| needs.get(*unit))
            .flatten()
            .collect();
        let free: Vec<&Key> = left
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
            all.push(unit.clone());
        }
    }
    all
}

/// What the move brought of each unit, with the prints each can have as it came.
type Came<'a> = BTreeMap<&'a Key, Vec<(Shelf, Vec<String>)>>;

fn came<'a>(journal: &'a Journal, own: &'a OnMachine) -> Came<'a> {
    let mut units: Came = BTreeMap::new();
    for kept in journal.kept.iter().filter(|k| k.ours) {
        // A later run that was cut off did not get to all of them.
        let came = [std::slice::from_ref(&kept.becomes), &kept.over].concat();
        let item = (kept.shelf.clone(), came);
        units.entry(&kept.unit).or_default().push(item);
    }
    // A file the person took along is part of its project, which stays whole.
    let files: Vec<&Key> = units.keys().copied().collect();
    for file in files.into_iter().filter(|unit| unit.kind() == "file") {
        let of = own.needs.get(file).and_then(|needs| needs.first());
        if let Some(of) = of.filter(|of| units.contains_key(of)) {
            let items = units.remove(file).unwrap_or_default();
            units.entry(of).or_default().extend(items);
        }
    }
    units
}

/// Turns off on the machine those of `on`.
fn turned_off(there: &mut There, on: &On) -> Result<(), Failure> {
    for (off, names) in [
        (["bots", "pause"], &on.bots),
        (["automations", "disable"], &on.automations),
    ] {
        for name in names {
            // One that was removed there is off.
            if let Some((why, false)) = there.refused(&[off[0], off[1], "--", name])? {
                let message = format!("{name} may still be on on {}: {why}", there.name);
                return Err(Failure::internal(message));
            }
        }
    }
    Ok(())
}

pub(super) fn undo(call: &Call, name: &str) -> Result<Value, Failure> {
    let from = Side::here(call)?;
    let machine = store::find(name)?;
    let done = journal::alone(&from, || {
        let mut journal = found(&from, name)?;
        let own = journal.machine.clone().unwrap_or_default();
        let mut there = There::open(&machine)?;
        let seen = there.look(Vec::new(), journal.mark())?;
        let mut others = Vec::new();
        if made_again(&journal, &seen) {
            journal.kept.clear();
            others = elsewhere(own.on.as_ref());
        }
        let mut units = came(&journal, &own);
        let titles: BTreeMap<&Key, &str> = journal
            .kept
            .iter()
            .map(|k| (&k.unit, k.title.as_str()))
            .collect();
        let title = |unit: &Key| {
            let title = titles.get(unit).map(|title| (*title).to_owned());
            title.unwrap_or_else(|| unit.to_string())
        };
        let mut undoing = journal.clone();
        let (mut removed, mut stays) = (0, Vec::new());
        let mut kept: Vec<Key> = Vec::new();
        let mut notes: Option<Vec<Shelf>> = None;
        if let Some(own) = &mut undoing.machine {
            own.undoing = true;
            undoing.save(&from)?;
        }
        for unit in ordered(units.keys().copied().collect(), &own.needs) {
            let on = |stay: &&Key| {
                own.needs
                    .get(*stay)
                    .is_some_and(|needs| needs.contains(&unit))
            };
            let why = match kept.iter().find(on) {
                Some(stay) => Some(format!("\"{}\" stays, and needs it", title(stay))),
                None => {
                    let gone = Gone {
                        items: units.remove(&unit).unwrap_or_default(),
                        folders: own.folders.get(&unit).cloned().unwrap_or_default(),
                        each: vault::is(&unit),
                        unit: unit.clone(),
                    };
                    let left: Left = there.ask(&Ask::Remove(gone))?;
                    removed += usize::from(left.removed);
                    if vault::is(&unit) {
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
        let stays_there = |list, name: &str| {
            let shelf = On::shelf(list, name);
            let mut all = journal.kept.iter();
            all.any(|k| k.shelf == shelf && (!k.ours || kept.contains(&k.unit)))
        };
        let mut left = own.on.clone().unwrap_or_default();
        left.retain(stays_there);
        // What went can be copied again later.
        journal.kept.retain(|k| {
            let of = own.needs.get(&k.unit).and_then(|needs| needs.first());
            let of = of.filter(|_| k.unit.kind() == "file");
            kept.contains(&k.unit) || of.is_some_and(|of| kept.contains(of))
        });
        turned_off(&mut there, &left)?;
        if let Some(own) = &mut journal.machine {
            own.undoing = false;
            // What went is not to be started there again.
            own.waits.retain(|list, name| left.has(list, name));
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
                .retain(|k| !vault::is(&k.unit) || notes.contains(&k.shelf));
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
                Key::typed(unit),
                all.iter().map(|n| Key::typed(n)).collect(),
            )
        };
        let needs = [
            needs("session:b", &["project:a", "worktree:c"]),
            needs("worktree:c", &["project:a"]),
        ];
        let units = ["project:a", "session:b", "worktree:c"].map(Key::typed);
        assert_eq!(
            ordered(units.iter().collect(), &needs.into()),
            ["session:b", "worktree:c", "project:a"].map(Key::typed)
        );
    }
}
