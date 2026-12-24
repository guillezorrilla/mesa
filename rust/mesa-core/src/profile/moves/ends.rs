//! The two ends of a move whose copy is checked, each on a word of its own from the person: `finish`
//! removes the original, `undo` the copy. Each removes only what is still as the copy left it, whole
//! units, and says what it kept.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::copy::Shelves;
use super::item::Shelf;
use super::journal::{End, Journal, Kept, Left, State};
use super::shelves::files;
use super::shelves::lists::{self, List};
use super::side::{self, Side};
use crate::audit::event::{self, Event};
use crate::audit::records::moved::{self, Moved};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::receipts::record_scope::session_projects;
use crate::sessions::record::store;

type Units<'a> = BTreeMap<&'a str, Vec<&'a Kept>>;

fn units(journal: &Journal, wanted: impl Fn(&Kept) -> bool) -> Units<'_> {
    let mut units = Units::new();
    for kept in journal.kept.iter().filter(|kept| wanted(kept)) {
        units.entry(&kept.unit).or_default().push(kept);
    }
    units
}

/// The ones of `units` that `shelves` have something of: an earlier end may have removed the others.
fn present<'a>(shelves: &mut Shelves, units: &Units<'a>) -> Result<BTreeSet<&'a str>, Failure> {
    let mut found = BTreeSet::new();
    for (unit, all) in units {
        for kept in all {
            if shelves.print(&kept.shelf)?.is_some() {
                found.insert(*unit);
                break;
            }
        }
    }
    Ok(found)
}

/// What of `units` goes, and what stays with why.
#[derive(Default)]
struct Sorted<'a> {
    goes: Vec<&'a Kept>,
    /// The units that go now, without what was gone before.
    removed: Vec<&'a str>,
    stays: Vec<Value>,
}

impl<'a> Sorted<'a> {
    /// Asks `why` of each unit; the projects come last, and stay when `tied` says why.
    fn of(
        (units, there): (Units<'a>, BTreeSet<&str>),
        mut why: impl FnMut(&str, &[&Kept]) -> Result<Option<String>, Failure>,
        tied: impl Fn(&str) -> Option<String>,
    ) -> Result<Sorted<'a>, Failure> {
        let mut sorted = Sorted::default();
        let (projects, rest): (Units, Units) = units
            .into_iter()
            .partition(|(unit, _)| unit.starts_with("project:"));
        for (unit, kept) in rest.into_iter().chain(projects) {
            let mut stays = why(unit, &kept)?;
            if let Some(name) = unit.strip_prefix("project:") {
                let left = !sorted.stays.is_empty();
                let left =
                    left.then(|| "it stays until everything else of the move can go".to_owned());
                stays = stays.or_else(|| tied(name)).or(left);
            }
            match stays {
                None => {
                    if there.contains(unit) {
                        sorted.removed.push(unit);
                    }
                    sorted.goes.extend(kept);
                }
                Some(why) => {
                    let title = &kept[0].title;
                    sorted
                        .stays
                        .push(json!({"key": unit, "title": title, "why": why}));
                }
            }
        }
        Ok(sorted)
    }

    /// Removes what goes from `side`: the files, then the entries, the projects last. `print` is what
    /// each has there.
    fn remove(&self, side: &Side, print: impl Fn(&Kept) -> String) -> Result<(), Failure> {
        let mut lists: BTreeMap<List, Vec<(String, String)>> = BTreeMap::new();
        for kept in &self.goes {
            match &kept.shelf {
                Shelf::List(list, key) => {
                    let own = lists.entry(*list).or_default();
                    own.push((key.clone(), print(kept)));
                }
                // Gone already when an earlier run was cut off.
                shelf if files::print_at(side, shelf)?.is_none() => {}
                shelf => files::remove(side, shelf)?,
            }
        }
        for (list, gone) in lists {
            lists::take(side, list, &gone)?;
        }
        Ok(())
    }

    /// Says in the Audit log of `side` which projects left it.
    fn say(&self, side: &Side) {
        let projects = self.removed.iter();
        for name in projects.filter_map(|unit| unit.strip_prefix("project:")) {
            event::note(
                &side.call,
                Event {
                    action: "project.moved_out",
                    target: Some(name),
                    project: Some(name),
                    ..Event::default()
                },
            );
        }
    }
}

/// What the end `how` did. The move is over once nothing stays; else it keeps what does, if anything went.
pub(super) fn ended(
    (removed, stays): (usize, Vec<Value>),
    mut journal: Journal,
    from: &Side,
    how: End,
) -> Result<Value, Failure> {
    let again = journal.left.as_ref().is_some_and(|left| left.how == how);
    if stays.is_empty() {
        journal.state = match how {
            End::Finish => State::Finished,
            End::Undo => State::Undone,
        };
        journal.left = None;
    } else if removed > 0 || again {
        let stays = stays.clone();
        journal.left = Some(Left { how, stays });
    }
    journal.save(from)?;
    Ok(json!({"move": journal.id, "removed": removed, "stays": stays}))
}

/// Why the project `name` cannot leave `side` yet: a session is on it.
fn on_it(side: &Side) -> Result<impl Fn(&str) -> Option<String>, Failure> {
    let (records, _) = super::kinds::sessions::records(side)?;
    let on: Vec<(String, bool, Vec<String>)> = records
        .iter()
        .map(|r| {
            let title = store::title(&Value::Object(r.clone()), &store::label(r));
            (title, r.contains_key("endedAt"), session_projects(r))
        })
        .collect();
    Ok(move |name: &str| {
        let live = on
            .iter()
            .find(|(_, ended, of)| !ended && of.iter().any(|p| p == name));
        live.map(|(title, ..)| format!("its session \"{title}\" still runs: end it first"))
    })
}

/// Removes the original of the move `id`.
pub(super) fn finish(call: &Call, id: &str) -> Result<Value, Failure> {
    let from = Side::here(call)?;
    super::journal::alone(&from, || {
        let journal = Journal::find(&from, id)?;
        match journal.state {
            State::Copied => {}
            State::Copying => {
                let message = "the copy was cut off: run the same mesa profile move again first";
                return Err(Failure::usage(message));
            }
            State::Finished => return Err(Failure::usage("the original is removed already")),
            State::Undone => return Err(Failure::usage("this move was taken back")),
        }
        let to = Side::there(call, &journal.to)?;
        side::apart(&from, &to)?;
        side::all_sent(&from, "finish")?;
        // A vault that was copied whole stays whole, also when it was with another move.
        let whole = Journal::any_whole(&from)?;
        let goes = |kept: &Kept| !(whole && kept.shelf.of_vault());
        let (mut here, mut there) = (Shelves::of(&from), Shelves::of(&to));
        let why = |unit: &str, kept: &[&Kept]| -> Result<Option<String>, Failure> {
            for kept in kept {
                if !kept.checked {
                    let why = "its copy was not made: run the move again to see why";
                    return Ok(Some(why.into()));
                }
                let copy = match &kept.shelf {
                    // The line is made again when its note changes.
                    Shelf::List(List::Index, _) => continue,
                    // A session that went on there has its readings under the new one.
                    Shelf::List(List::Usage, id) => Shelf::Profile(format!("sessions/{id}.json")),
                    shelf => shelf.clone(),
                };
                if there.print(&copy)?.is_none() {
                    return Ok(Some(format!("its copy is gone from {}", to.name)));
                }
                if here.print(&kept.shelf)?.is_some_and(|now| now != kept.was) {
                    let why = "it changed since it was copied: run the move again to copy that too";
                    return Ok(Some(why.into()));
                }
            }
            if shelves(&from, unit)?.iter().any(|shelf| {
                let stays = whole && shelf.of_vault();
                !stays && kept.iter().all(|k| k.shelf != *shelf)
            }) {
                let why =
                    "more of it is new since it was copied: run the move again to copy that too";
                return Ok(Some(why.into()));
            }
            Ok(working(&from, unit))
        };
        let units = units(&journal, goes);
        let now = present(&mut Shelves::of(&from), &units)?;
        let sorted = Sorted::of((units, now), why, on_it(&from)?)?;
        sorted.remove(&from, |kept| kept.was.clone())?;
        sorted.say(&from);
        let done = (sorted.removed.len(), sorted.stays);
        ended(done, journal, &from, End::Finish)
    })
}

/// What of `unit` is in `side` now, where a unit can grow.
fn shelves(side: &Side, unit: &str) -> Result<Vec<Shelf>, Failure> {
    match unit.split_once(':') {
        Some(("session", id)) => Ok(super::kinds::sessions::shelves(side, id)),
        Some(("bot", name)) => super::kinds::bots::shelves(side, name),
        Some(("tasks", graph)) => super::kinds::tasks::graph(side, graph),
        _ => Ok(Vec::new()),
    }
}

/// Why `unit` is not to be removed when it is a bot: a session of it runs.
pub(super) fn working(side: &Side, unit: &str) -> Option<String> {
    let name = unit.strip_prefix("bot:")?;
    let (records, _) = super::kinds::sessions::records(side).ok()?;
    let own = |r: &&serde_json::Map<String, Value>| {
        r.get("bot").is_some_and(|bot| bot == name) && !r.contains_key("endedAt")
    };
    records
        .iter()
        .any(|r| own(&r))
        .then(|| "it has a session that has not ended".to_owned())
}

/// Removes the copy the move `id` made. What the target had before, and what changed there since, stays.
pub(super) fn undo(call: &Call, id: &str) -> Result<Value, Failure> {
    let from = Side::here(call)?;
    super::journal::alone(&from, || {
        let journal = Journal::find(&from, id)?;
        match journal.state {
            State::Copied | State::Copying => {}
            State::Undone => return Err(Failure::usage("this move was taken back already")),
            State::Finished => {
                let message = format!(
                    "the original is removed: move the projects back from {} instead (mesa --profile {} profile move ... --to {})",
                    journal.to, journal.to, from.name
                );
                return Err(Failure::usage(message));
            }
        }
        let to = Side::there(call, &journal.to)?;
        side::apart(&from, &to)?;
        let (mut here, mut there) = (Shelves::of(&from), Shelves::of(&to));
        let why = |unit: &str, kept: &[&Kept]| -> Result<Option<String>, Failure> {
            for kept in kept {
                if here.print(&kept.shelf)?.is_none() {
                    return Ok(Some(format!("its original is gone from {}", from.name)));
                }
                if there
                    .print(&kept.shelf)?
                    .is_some_and(|now| now != kept.becomes)
                {
                    return Ok(Some(format!("it changed in {} since", to.name)));
                }
            }
            Ok(working(&to, unit))
        };
        let units = units(&journal, |k| k.ours);
        let now = present(&mut Shelves::of(&to), &units)?;
        let sorted = Sorted::of((units, now), why, on_it(&to)?)?;
        sorted.remove(&to, |kept| kept.becomes.clone())?;
        moved::forget(&to.call, &records(&to, &sorted.goes)?)?;
        // The log has said that they came, and nothing is taken out of a log.
        sorted.say(&to);
        let done = (sorted.removed.len(), sorted.stays);
        ended(done, journal, &from, End::Undo)
    })
}

/// The records of `kept` that are gone from `side`. One whose record was there before stays held, though
/// a later file of it was this move's.
fn records(side: &Side, kept: &[&Kept]) -> Result<Moved, Failure> {
    let mut gone = Moved::default();
    for kept in kept {
        if let Some(id) = kept.unit.strip_prefix("session:") {
            let record = Shelf::Profile(format!("sessions/{id}.json"));
            if files::print_at(side, &record)?.is_none() {
                gone.sessions.insert(id.to_owned(), String::new());
            }
        } else if let Some(id) = kept.unit.strip_prefix("receipt:")
            && files::print_at(side, &kept.shelf)?.is_none()
        {
            gone.receipts.insert(id.to_owned());
        }
    }
    Ok(gone)
}
