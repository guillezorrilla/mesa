//! The copy to a machine: everything of a plan sent there, in lines of a few megabytes, then its prints
//! read again and compared. Nothing on the Mac is touched, and what arrived stays when the connection
//! drops: the same command goes on from there.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::plan::{Plan, Vault};
use super::progress::Progress;
use super::sending::Sending;
use super::there::There;
use super::vault;
use super::wire::Ask;
use crate::cli::output::Failure;
use crate::profile::moves::copy::note;
use crate::profile::moves::item::{Item, Shelf, Unit};
use crate::profile::moves::journal::{Journal, Kept, OnMachine, State};
use crate::profile::moves::plan::Step;
use crate::profile::moves::shelves::files;
use crate::profile::moves::side::Side;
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
    let held = own.held;
    let fills = plan.vault == Vault::Fills;
    own.fills |= fills;
    own.without.clone_from(&plan.without);
    own.connect.clone_from(&plan.connect);
    own.needs.extend(std::mem::take(&mut plan.needs));
    own.folders.extend(std::mem::take(&mut plan.folders));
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
    let sessions = plan.sorted.goes.iter().zip(&plan.steps);
    let sessions = sessions
        .filter(|(unit, steps)| unit.kind == "session" && steps.contains(&Step::Place))
        .map(|(unit, _)| (unit.id.clone(), plan.now.clone()));
    let mark = match journal.mark() {
        Some(mark) => mark,
        None => crate::shared::state::new_uuid()?[..8].to_owned(),
    };
    let hold = Ask::Hold {
        id: mark.clone(),
        sessions: sessions.collect(),
        // The run that sent the vault may have been cut off before this.
        receipts: matches!(plan.vault, Vault::Goes | Vault::Fills | Vault::Went) && !held,
    };
    let _: Value = plan.there.ask(&hold)?;
    if let Some(own) = &mut journal.machine {
        own.held = true;
        own.mark = Some(mark.clone());
        journal.save(&plan.from)?;
    }
    let mut sending = Sending {
        from: &plan.from,
        there: &mut plan.there,
        journal: &mut journal,
        line: Vec::new(),
        full: 0,
        progress,
    };
    // What names a thing goes after it: the records, then the lists, the projects last of all.
    let mut items: Vec<(&Item, Step, String)> = Vec::new();
    for (unit, steps) in plan.sorted.goes.iter().zip(&plan.steps) {
        if fills || unit.key() != vault::UNIT {
            for (item, step) in unit.items.iter().zip(steps) {
                items.push((item, *step, phase(unit, item)));
            }
        }
    }
    items.sort_by_key(|(item, _, at)| match &item.shelf {
        Shelf::List(list, _) => (3, Some(*list)),
        _ => (
            ["session", "settings"]
                .iter()
                .position(|p| p == at)
                .map_or(1, |n| n * 2),
            None,
        ),
    });
    for (item, step, at) in &items {
        if matches!(step, Step::Place | Step::Renew) {
            sending.progress.at(at);
            sending.item(item)?;
        }
    }
    sending.flush()?;
    drop(sending);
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
    Ok(journal)
}

/// What the person sees on its way while `item` of `unit` is.
fn phase(unit: &Unit, item: &Item) -> String {
    match (unit.kind, &item.shelf) {
        ("vault", _) => "vault".to_owned(),
        ("project", Shelf::Home(_)) => unit.key(),
        ("file", _) => format!("project:{}", unit.id.split('/').next().unwrap_or_default()),
        ("session" | "worktree", Shelf::Home(_)) => "session".to_owned(),
        _ => "settings".to_owned(),
    }
}

/// Checks the notes the vault's own copy brought, which git has compared already: one it left out is not
/// this move's, and one that changed here while it was copied is there as git took it.
fn notes(from: &Side, there: &mut There, journal: &mut Journal) -> Result<(), Failure> {
    let own = |k: &Kept| k.unit == vault::UNIT && !k.checked;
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
        Some(_) if !any => journal.kept.retain(|k| k.unit != vault::UNIT),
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
fn check(
    there: &mut There,
    journal: &Journal,
    items: &[(&Item, Step, String)],
) -> Result<(), Failure> {
    let becomes: BTreeMap<&Shelf, &str> = journal
        .kept
        .iter()
        .map(|k| (&k.shelf, k.becomes.as_str()))
        .collect();
    let sent = items.iter().filter(|(item, step, _)| {
        // Those lists check what is added to them.
        let merges = matches!(item.shelf, Shelf::List(list, _) if list.merges());
        // Someone may look at a repository there meanwhile.
        let looked = super::again::looked_at(&item.shelf);
        matches!(step, Step::Place | Step::Renew)
            && !merges
            && !looked
            && becomes.contains_key(&item.shelf)
    });
    let shelves: Vec<Shelf> = sent.map(|(item, ..)| item.shelf.clone()).collect();
    for (shelf, print) in shelves.iter().zip(there.prints(&shelves)?) {
        if print.as_deref() != becomes.get(shelf).copied() {
            return Err(not_the_same(&shelf.shown()));
        }
    }
    Ok(())
}
