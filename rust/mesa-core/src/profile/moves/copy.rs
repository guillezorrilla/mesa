//! The copy: everything of a plan put in the target and read again. The original is not touched.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::item::{Item, Shelf, Unit};
use super::journal::{Journal, Kept, State};
use super::plan::{Plan, Step};
use super::shelves::files;
use super::shelves::lists::{self, Entry, List};
use super::side::Side;
use crate::audit::event::{self, Event};
use crate::audit::records::moved::{self, Moved};
use crate::cli::output::Failure;

/// What is on the shelves of one side, each list read once.
pub(super) struct Shelves<'a> {
    side: &'a Side,
    lists: BTreeMap<List, BTreeMap<String, String>>,
}

impl<'a> Shelves<'a> {
    pub fn of(side: &'a Side) -> Shelves<'a> {
        Shelves {
            side,
            lists: BTreeMap::new(),
        }
    }

    /// The print of what is on `shelf`; none when it is empty.
    pub fn print(&mut self, shelf: &Shelf) -> Result<Option<String>, Failure> {
        let Shelf::List(list, key) = shelf else {
            return files::print_at(self.side, shelf);
        };
        if !self.lists.contains_key(list) {
            let all = lists::prints(self.side, *list)?;
            self.lists.insert(*list, all);
        }
        Ok(self.lists[list].get(key).cloned())
    }
}

/// Makes the target profile when there is none, copies and checks. The journal says `copied` only when
/// every item reads as it should.
pub(super) fn run(mut plan: Plan) -> Result<Journal, Failure> {
    if plan.to.fresh.is_some() {
        match plan.to.is_new() {
            true => create(&plan)?,
            false => give_vault(&plan.to)?,
        }
        plan.to = Side::there(&plan.to.call, &plan.to.name)?;
        super::side::apart(&plan.from, &plan.to)?;
    }
    let projects = plan.projects.iter().map(|p| p.name.clone()).collect();
    // One that was cut off has not said yet that anything came.
    let cut = plan
        .journal
        .as_ref()
        .is_some_and(|j| j.state == State::Copying);
    let mut journal = match plan.journal.take() {
        Some(journal) => journal,
        None => Journal::new(&plan.to.name, &plan.now, projects)?,
    };
    note(&mut journal, plan.sorted.goes.iter().zip(&plan.steps));
    journal.whole = plan.whole;
    journal.take = plan.take.iter().cloned().collect();
    journal.state = State::Copying;
    journal.left = None;
    journal.save(&plan.from)?;
    let new = hold(&plan)?;
    place(&plan)?;
    check(&plan)?;
    if cut || plan.steps.iter().flatten().any(|s| *s == Step::Place) {
        said(&plan, &new);
    }
    let there: BTreeSet<&Shelf> = items(&plan).map(|(item, _)| &item.shelf).collect();
    for kept in journal.kept.iter_mut().filter(|k| there.contains(&k.shelf)) {
        kept.checked = true;
        kept.over.clear();
    }
    journal.state = State::Copied;
    journal.save(&plan.from)?;
    Ok(journal)
}

fn create(plan: &Plan) -> Result<(), Failure> {
    let to = &plan.to;
    let path = |key: &str| to.path(key).display().to_string();
    let paths =
        json!({"root": path("root"), "config": path("config"), "sessions": path("sessions")});
    let agent = plan.from.config["defaultAgent"].as_str();
    let vault = to.vault.display().to_string();
    crate::profile::init::create(&paths, &vault, agent, None).map(drop)
}

/// Makes the vault of a profile that is there, and has its config name it.
fn give_vault(to: &Side) -> Result<(), Failure> {
    // Its Receipts are in the old one.
    super::side::all_sent(to, "move")?;
    crate::vault::layout::initialised(&to.vault, false)?;
    let vault = json!(to.vault);
    crate::profile::config_set::put(&to.call, "vault", Some(vault)).map(drop)
}

/// Every item with its step.
fn items(plan: &Plan) -> impl Iterator<Item = (&Item, Step)> {
    let units = plan.sorted.goes.iter().zip(&plan.steps);
    units.flat_map(|(unit, steps)| unit.items.iter().zip(steps.iter().copied()))
}

/// Writes in `journal` what is to arrive. What an earlier run put there stays this move's.
pub(super) fn note<'a>(
    journal: &mut Journal,
    goes: impl Iterator<Item = (&'a Unit, &'a Vec<Step>)>,
) {
    let mut kept: BTreeMap<Shelf, Kept> = std::mem::take(&mut journal.kept)
        .into_iter()
        .map(|kept| (kept.shelf.clone(), kept))
        .collect();
    for (unit, steps) in goes {
        for (item, step) in unit.items.iter().zip(steps) {
            if *step == Step::Left {
                continue;
            }
            let before = kept.remove(&item.shelf).filter(|k| k.ours);
            let mut own = Kept {
                unit: unit.key(),
                title: unit.title.clone(),
                shelf: item.shelf.clone(),
                was: item.was.clone(),
                becomes: item.becomes.clone(),
                ours: *step != Step::There || before.is_some(),
                over: Vec::new(),
                // One that was cut off later is no less checked for what it had.
                checked: *step == Step::There
                    && before
                        .as_ref()
                        .is_some_and(|b| b.checked && b.becomes == item.becomes),
            };
            if let Some(before) = before.filter(|_| *step == Step::Renew) {
                own.over = before.over;
                own.over.push(before.becomes);
            }
            kept.insert(item.shelf.clone(), own);
        }
    }
    journal.kept = kept.into_values().collect();
}

/// Marks the records that are about to arrive, so the Audit log of the target leaves them out, and gives
/// them. This is before the first of them is there.
fn hold(plan: &Plan) -> Result<Moved, Failure> {
    let mut new = Moved::default();
    for (unit, steps) in plan.sorted.goes.iter().zip(&plan.steps) {
        if !steps.contains(&Step::Place) {
            continue;
        }
        match unit.kind {
            "session" => _ = new.sessions.insert(unit.id.clone(), plan.now.clone()),
            "receipt" => _ = new.receipts.insert(unit.id.clone()),
            _ => {}
        }
    }
    if new.count() > 0 {
        moved::hold(&plan.to.call, &new)?;
    }
    Ok(new)
}

fn place(plan: &Plan) -> Result<(), Failure> {
    let mut entries: BTreeMap<List, Vec<Entry>> = BTreeMap::new();
    let mut shelves = Shelves::of(&plan.to);
    for (item, step) in items(plan).filter(|(_, step)| matches!(step, Step::Place | Step::Renew)) {
        let Shelf::List(list, key) = &item.shelf else {
            files::place(&plan.from, &plan.to, item, step == Step::Renew)?;
            continue;
        };
        let entry = serde_json::from_slice(item.next.as_deref().unwrap_or_default());
        let entry = entry.map_err(|e| Failure::internal(e.to_string()))?;
        let over = shelves.print(&item.shelf)?.filter(|_| step == Step::Renew);
        entries
            .entry(*list)
            .or_default()
            .push((key.clone(), entry, over));
    }
    for (list, entries) in entries {
        lists::put(&plan.to, list, entries)?;
    }
    Ok(())
}

/// Reads all that was put there again.
fn check(plan: &Plan) -> Result<(), Failure> {
    let mut shelves = Shelves::of(&plan.to);
    for (item, step) in items(plan).filter(|(_, step)| matches!(step, Step::Place | Step::Renew)) {
        // Those lists check what is added to them.
        if matches!(item.shelf, Shelf::List(list, _) if list.merges()) {
            continue;
        }
        if shelves.print(&item.shelf)?.as_ref() != Some(&item.becomes) {
            let message = format!(
                "the copy of {} is not what it should be ({step:?}); the original is untouched",
                item.shelf.shown()
            );
            return Err(Failure::internal(message));
        }
    }
    Ok(())
}

/// Says in the target's Audit log that projects came, and how many records it leaves out.
fn said(plan: &Plan, new: &Moved) {
    let names: BTreeSet<&str> = plan.projects.iter().map(|p| &*p.name).collect();
    for name in names {
        event::note(
            &plan.to.call,
            Event {
                action: "project.moved_in",
                target: Some(name),
                project: Some(name),
                data: held(new),
                ..Event::default()
            },
        );
    }
}

fn held(new: &Moved) -> Value {
    json!({"heldSessions": new.sessions.len(), "heldReceipts": new.receipts.len()})
}
