//! The copy to a machine: everything of a plan sent there, in lines of a few megabytes, then its prints
//! read again and compared. Nothing on the Mac is touched, and what arrived stays when the connection
//! drops: the same command goes on from there.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::in_git::looked_at;
use super::plan::Plan;
use super::progress::{COMPARE, Progress, step_of};
use super::sending::Sending;
use super::there::There;
use super::vault::{self, Vault};
use super::wire::Ask;
use crate::cli::output::Failure;
use crate::profile::moves::copy::note;
use crate::profile::moves::item::{Item, Shelf, Unit};
use crate::profile::moves::journal::{Journal, Kept, OnMachine, State};
use crate::profile::moves::key::Key;
use crate::profile::moves::shelves::files;
use crate::profile::moves::side::Side;
use crate::profile::moves::step::Step;
use crate::worktrees::sizes::format_bytes;

/// Copies and checks. The journal says `copied` only when every item reads there as it should.
pub(super) fn run(mut plan: Plan) -> Result<Journal, Failure> {
    if !plan.fits() {
        return Err(Failure::usage(format!(
            "{} has no room for it: {} go, and {} are free",
            plan.machine.name,
            format_bytes(plan.bytes() as f64),
            format_bytes(plan.seen.free as f64)
        )));
    }
    // One that was cut off is in the Audit log already.
    let goes_on = plan
        .journal
        .as_ref()
        .is_some_and(|j| j.state == State::Copying);
    let again = plan
        .journal
        .as_ref()
        .is_some_and(|j| j.state == State::Copied);
    let mut journal = match plan.journal.take() {
        Some(journal) => journal,
        None => Journal::new(&plan.machine.name, &plan.now, plan.projects.clone())?,
    };
    note(&mut journal, plan.sorted.goes.iter().zip(&plan.steps));
    for (shelf, print) in &plan.looked {
        let kept = journal.kept.iter_mut().find(|k| k.shelf == *shelf);
        kept.into_iter().for_each(|k| k.over.push(print.clone()));
    }
    let mut own = journal.machine.take().unwrap_or_default();
    let fills = plan.vault == Vault::Fills;
    own.fills |= fills;
    own.without.clone_from(&plan.without);
    own.connect.clone_from(&plan.connect);
    own.needs.extend(plan.needs.clone());
    own.folders.extend(std::mem::take(&mut plan.folders));
    let items = ordered(&plan.sorted.goes, &plan.steps, &plan.needs, fills);
    own.steps = steps_of(plan.vault.comes(), &items);
    journal.machine = Some(OnMachine { used: false, ..own });
    journal.projects.clone_from(&plan.projects);
    journal.take = plan.take.iter().cloned().collect();
    journal.state = State::Copying;
    journal.left = None;
    journal.save(&plan.from)?;
    if !goes_on {
        crate::machines::command::note(&plan.from.call, "machine.moved_to", &plan.machine);
    }

    let mut progress = Progress::new(&plan, &journal);
    match plan.vault {
        Vault::Goes => {
            _ = crate::machines::vault::copied(&plan.from.call, &plan.machine)?;
            progress.add(plan.vault_bytes());
        }
        Vault::Out if plan.seen.vault.is_none() => {
            _ = crate::machines::vault::empty(&plan.machine)?;
        }
        _ => {}
    }
    // One by one they are checked with the rest.
    if !journal.machine.as_ref().is_some_and(|own| own.fills) {
        notes(&plan.from, &mut plan.there, &mut journal)?;
    }
    journal.save(&plan.from)?;
    let mark = held(&mut plan, &mut journal)?;
    let items = ordered(&plan.sorted.goes, &plan.steps, &plan.needs, fills);
    let mut sending = Sending::new(&plan.from, &mut plan.there, &mut journal, &mut progress);
    for (item, step, at) in &items {
        if step.sends() {
            sending.progress.at(at);
            sending.item(item)?;
        }
    }
    sending.flush()?;
    progress.at(COMPARE);
    if fills {
        // Those that came one by one were not there at the first.
        let receipts = Ask::Hold {
            id: mark,
            sessions: BTreeMap::new(),
            receipts: true,
        };
        let _: Value = plan.there.ask(&receipts)?;
    }
    check(&mut plan.there, &journal, &items)?;
    let there = items.iter().filter(|(_, step, _)| *step != Step::Left);
    let there: BTreeSet<&Shelf> = there.map(|(item, ..)| &item.shelf).collect();
    for kept in journal.kept.iter_mut().filter(|k| there.contains(&k.shelf)) {
        kept.checked = true;
        kept.over.clear();
    }
    let came = plan.sorted.goes.iter().zip(&plan.steps);
    let came = came
        .filter(|(unit, steps)| unit.kind == "project" && steps.contains(&Step::Place))
        .map(|(unit, _)| unit.id.clone());
    let _: Value = plan.there.ask(&Ask::Settle {
        projects: came.collect(),
    })?;
    if let Some(own) = journal.machine.as_mut().filter(|_| fills) {
        own.fills = false;
    }
    journal.state = State::Copied;
    journal.save(&plan.from)?;
    progress.over();
    // After a later copy they stay off when the person took them away there.
    if !again {
        crate::machines::vault::services(&plan.machine);
    }
    Ok(journal)
}

/// Has the machine hold back from its Audit log the records that are about to arrive, and keep the mark of the
/// move, which it gives.
fn held(plan: &mut Plan, journal: &mut Journal) -> Result<String, Failure> {
    let sessions = plan.sorted.goes.iter().zip(&plan.steps);
    let sessions = sessions
        .filter(|(unit, steps)| unit.kind == "session" && steps.contains(&Step::Place))
        .map(|(unit, _)| (unit.id.clone(), plan.now.clone()));
    let before = journal.machine.as_ref().is_some_and(|own| own.held);
    let mark = match journal.mark() {
        Some(mark) => mark,
        None => crate::shared::state::new_uuid()?[..8].to_owned(),
    };
    let hold = Ask::Hold {
        id: mark.clone(),
        sessions: sessions.collect(),
        // The run that sent the vault may have been cut off before this.
        receipts: plan.vault.comes() && !before,
    };
    let _: Value = plan.there.ask(&hold)?;
    if let Some(own) = &mut journal.machine {
        own.held = true;
        own.mark = Some(mark.clone());
        journal.save(&plan.from)?;
    }
    Ok(mark)
}

/// An item on its way, with what the person sees meanwhile.
type Going<'a> = (&'a Item, Step, String);

/// The items of `goes` in the order they are sent; the vault's when it `fills` one that is there.
fn ordered<'a>(
    goes: &'a [Unit],
    steps: &[Vec<Step>],
    needs: &BTreeMap<Key, Vec<Key>>,
    fills: bool,
) -> Vec<Going<'a>> {
    // What names a thing goes after it: the records, then the lists, the projects last of all.
    let mut items: Vec<(u8, Going)> = Vec::new();
    for (unit, steps) in goes.iter().zip(steps) {
        if fills || !vault::is(&unit.key()) {
            for (item, step) in unit.items.iter().zip(steps) {
                let at = phase(unit, item, needs);
                items.push((place(item, &at), (item, *step, at)));
            }
        }
    }
    items.sort_by_key(|(place, (item, ..))| match &item.shelf {
        Shelf::List(list, _) => (*place, Some(*list)),
        _ => (*place, None),
    });
    items.into_iter().map(|(_, going)| going).collect()
}

/// When `item`, on its way as `at`, goes: notes, chats and worktrees, then projects, then the rest, the lists
/// last. So each step is over before the next one begins.
fn place(item: &Item, at: &str) -> u8 {
    match (&item.shelf, at) {
        (Shelf::List(..), _) => 4,
        (_, "vault") => 0,
        (_, "session") => 1,
        (_, "settings") => 3,
        _ => 2,
    }
}

/// The steps of a copy of `items`, in the order they go, the vault first when it `comes`: also those an
/// earlier run did.
fn steps_of(comes: bool, items: &[Going]) -> Vec<String> {
    let goes = items.iter().filter(|(_, step, _)| *step != Step::Left);
    let goes = goes.map(|(.., at)| step_of(at));
    let mut steps: Vec<String> = Vec::new();
    for step in comes
        .then_some("vault")
        .into_iter()
        .chain(goes)
        .chain([COMPARE])
    {
        if !steps.iter().any(|known| known == step) {
            steps.push(step.to_owned());
        }
    }
    steps
}

/// What the person sees on its way while `item` of `unit` is.
fn phase(unit: &Unit, item: &Item, needs: &BTreeMap<Key, Vec<Key>>) -> String {
    // A file that was asked about is seen with the project it is of, also one of a worktree.
    let of = |key: &Key| needs.get(key).and_then(|needs| needs.first());
    match (unit.kind, &item.shelf) {
        ("vault", _) => "vault".to_owned(),
        ("project", Shelf::Home(_)) => unit.key().to_string(),
        ("file", _) => match std::iter::successors(of(&unit.key()), |key| of(key)).last() {
            Some(project) if project.kind() == "project" => project.to_string(),
            _ => "settings".to_owned(),
        },
        ("session" | "worktree", Shelf::Home(_)) => "session".to_owned(),
        _ => "settings".to_owned(),
    }
}

/// Checks the notes the vault's own copy brought, which git has compared already: one it left out is not
/// this move's, and one that changed here while it was copied is there as git took it.
fn notes(from: &Side, there: &mut There, journal: &mut Journal) -> Result<(), Failure> {
    let own = |k: &Kept| vault::is(&k.unit) && !k.checked;
    let shelves: Vec<Shelf> = journal
        .kept
        .iter()
        .filter(|k| own(k))
        .map(|k| k.shelf.clone())
        .collect();
    if shelves.is_empty() {
        return Ok(());
    }
    let prints = there.prints(&shelves)?;
    let mut prints: BTreeMap<Shelf, Option<String>> = shelves.into_iter().zip(prints).collect();
    let mut wrong = None;
    let mut any = false;
    journal.kept.retain_mut(|kept| {
        if !own(kept) {
            return true;
        }
        let Some(print) = prints.remove(&kept.shelf).flatten() else {
            return false;
        };
        if print == kept.becomes {
            any = true;
        } else if files::print_at(from, &kept.shelf).ok().flatten().as_ref() == Some(&kept.was) {
            wrong = Some(kept.shelf.shown());
        }
        kept.becomes = print;
        kept.checked = true;
        true
    });
    match wrong {
        // Not one is as it was sent: the vault there is another one.
        Some(_) if !any => journal.kept.retain(|k| !vault::is(&k.unit)),
        Some(name) => return Err(not_the_same(&name)),
        None => {}
    }
    Ok(())
}

fn not_the_same(name: &str) -> Failure {
    Failure::internal(format!(
        "the copy of {name} is not what it should be; the original is untouched"
    ))
}

/// Reads there again all that was sent.
fn check(there: &mut There, journal: &Journal, items: &[Going]) -> Result<(), Failure> {
    let becomes: BTreeMap<&Shelf, &str> = journal
        .kept
        .iter()
        .map(|k| (&k.shelf, k.becomes.as_str()))
        .collect();
    let sent = items.iter().filter(|(item, step, _)| {
        // Those lists check what is added to them.
        let merges = item.shelf.merges();
        // Someone may look at a repository there meanwhile.
        let looked = looked_at(&item.shelf);
        step.sends() && !merges && !looked && becomes.contains_key(&item.shelf)
    });
    let shelves: Vec<Shelf> = sent.map(|(item, ..)| item.shelf.clone()).collect();
    for (shelf, print) in shelves.iter().zip(there.prints(&shelves)?) {
        if print.as_deref() != becomes.get(shelf).copied() {
            return Err(not_the_same(&shelf.shown()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_was_asked_about_is_seen_with_what_it_is_of() {
        let tree = Key::new("worktree", "x/session-kelp");
        let file = |id: &str| Unit::new("file", id, id);
        let own = file("odd (session/kelp)/.env");
        let needs = [
            (own.key(), vec![tree.clone()]),
            (tree, vec![Key::project("odd")]),
            (file("odd/.env").key(), vec![Key::project("odd")]),
        ];
        let needs = needs.into();
        let item = Item {
            shelf: Shelf::Home("x/.env".into()),
            was: String::new(),
            becomes: String::new(),
            next: None,
            source: None,
        };
        let at = |unit: &Unit| phase(unit, &item, &needs);
        assert_eq!(at(&own), "project:odd");
        assert_eq!(at(&file("odd/.env")), "project:odd");
        assert_eq!(at(&file("skill/claude/tide/.env")), "settings");
    }
}
