//! What a later run of a move does with what an earlier one sent: a person may have used it there since, and
//! what they did is not taken back.

mod gone_on;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use crate::profile::moves::item::{Item, Shelf, Unit};
use crate::profile::moves::journal::Kept;
use crate::profile::moves::key::Key;
use crate::profile::moves::machine::in_git::{looked_at, split};
use crate::profile::moves::shelves::home;
use crate::profile::moves::step::{Step, step};

pub(in crate::profile::moves::machine) type Before<'a> = BTreeMap<&'a Shelf, &'a Kept>;
/// The worktrees the machine has, and what each is on (wire.rs `Seen`).
pub(in crate::profile::moves::machine) type Worktrees = BTreeMap<String, String>;

#[derive(Default)]
pub(in crate::profile::moves::machine) struct Again {
    /// For each item of the unit, in order.
    pub steps: Vec<Step>,
    /// What the machine has another version of.
    pub clash: Option<String>,
    /// The prints of files there that git wrote when someone only looked, and that are written over.
    pub looked: Vec<(Shelf, String)>,
    /// It is the machine's by now, and this Mac has changes that do not go.
    pub behind: bool,
    /// A branch that does not go, as a worktree there is on it and does not go either.
    pub held: bool,
    /// A merge or rebase that ended here and is still open there.
    pub open: bool,
    /// A fetched branch or a tag that does not go as a file, as an older one there is in its way. Where git had
    /// packed it, it goes in that file.
    pub old: bool,
}

/// What an earlier run sent of `item`, whole or not.
fn sent<'a>(item: &Item, before: &Before<'a>) -> Option<&'a Kept> {
    before.get(&item.shelf).copied().filter(|k| k.ours)
}

/// The files of a merge or rebase that were sent for `unit`, and that this Mac has no more.
pub(in crate::profile::moves::machine) fn ended<'a>(
    unit: &Unit,
    before: &Before<'a>,
) -> Vec<&'a Shelf> {
    const HEADS: [&str; 3] = ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD"];
    const FOLDERS: [&str; 3] = ["/rebase-merge/", "/rebase-apply/", "/sequencer/"];
    let key = unit.key();
    let items: BTreeSet<&Shelf> = unit.items.iter().map(|item| &item.shelf).collect();
    let of = |shelf: &Shelf| {
        split(shelf).is_some_and(|(_, rel)| {
            HEADS.iter().any(|head| rel.ends_with(head))
                || FOLDERS.iter().any(|f| format!("/{rel}").contains(f))
        })
    };
    let all = before
        .values()
        .filter(|k| k.ours && k.unit == key && of(&k.shelf));
    all.map(|k| &k.shelf)
        .filter(|shelf| !items.contains(shelf))
        .collect()
}

/// Whether what is there is in the way of `item`: git had a fetched branch or a tag `a` where it has `a/b`
/// by now, or the other way round. A branch of the person's own is none: a folder may be on it.
fn in_the_way(item: &Item, there: Option<&String>) -> bool {
    let of = split(&item.shelf).is_some_and(|(_, rel)| {
        let rel = rel.strip_prefix("logs/").unwrap_or(rel);
        rel.starts_with("refs/") && !rel.starts_with("refs/heads/")
    });
    of && item.becomes != home::FOLDER
        && there.is_some_and(|there| there == home::FOLDER || there == home::OTHER)
}

/// The branch a worktree is on, by its name in a repository: `refs/heads/tide`.
fn branch(worktree: &Unit) -> Option<String> {
    let head = worktree.items.iter().find(|item| {
        matches!(&item.shelf, Shelf::Home(path) if path.contains("/.git/worktrees/") && path.ends_with("/HEAD"))
    })?;
    let text = std::str::from_utf8(head.next.as_deref()?).ok()?;
    Some(text.strip_prefix("ref: ")?.trim().to_owned())
}

/// The steps of each of `goes`, of which the machine has `there`. `needs` has the project of a worktree.
pub(in crate::profile::moves::machine) fn steps(
    goes: &[Unit],
    there: &[&[Option<String>]],
    before: &Before,
    needs: &BTreeMap<Key, Vec<Key>>,
    there_are: &Worktrees,
) -> Vec<Again> {
    let project = |unit: &Unit| needs.get(&unit.key())?.first().cloned();
    let mut gone_on: BTreeSet<Key> = BTreeSet::new();
    for (unit, there) in goes.iter().zip(there) {
        if gone_on::used(unit, there, before, there_are) {
            gone_on.insert(unit.key());
            // A worktree shares its project's branches.
            if unit.kind == "worktree" {
                gone_on.extend(project(unit));
            }
        }
    }
    let mut branches: BTreeMap<Key, Vec<String>> = BTreeMap::new();
    let worktrees = goes.iter().filter(|u| u.kind == "worktree");
    for unit in worktrees.filter(|u| !gone_on.contains(&u.key())) {
        if let (Some(project), Some(branch)) = (project(unit), branch(unit)) {
            branches.entry(project).or_default().push(branch);
        }
    }
    let updated = |worktree: &str| {
        let mut own = goes
            .iter()
            .filter(|u| u.kind == "worktree" && !gone_on.contains(&u.key()));
        own.any(|unit| {
            unit.items.iter().any(|item| {
                matches!(&item.shelf, Shelf::Home(path) if path.strip_prefix(worktree).is_some_and(|p| p.starts_with('/')))
            })
        })
    };
    let mut held: BTreeSet<String> = BTreeSet::new();
    for (worktree, head) in there_are.iter().filter(|(worktree, _)| !updated(worktree)) {
        if let (Some((git, _)), Some(branch)) = (
            worktree.rsplit_once("/worktrees/"),
            head.strip_prefix("ref: "),
        ) {
            held.extend([format!("{git}/{branch}"), format!("{git}/logs/{branch}")]);
        }
    }
    let mut lacks: BTreeSet<(Key, String)> = BTreeSet::new();
    let mut all: Vec<Again> = Vec::new();
    for (unit, there) in goes.iter().zip(there) {
        let key = unit.key();
        if !gone_on.contains(&key) {
            all.push(copied(unit, there, before, &held));
            continue;
        }
        let wanted = branches.get(&key).map(Vec::as_slice).unwrap_or_default();
        let (again, came) = gone_on::left(unit, there, before, (wanted, &held));
        let gone = wanted.iter().filter(|branch| !came.contains(*branch));
        lacks.extend(gone.map(|branch| (key.clone(), branch.clone())));
        all.push(again);
    }
    // A worktree is of no use without the commit it is on.
    for (unit, again) in goes
        .iter()
        .zip(&mut all)
        .filter(|(u, _)| u.kind == "worktree")
    {
        if let (Some(project), Some(branch)) = (project(unit), branch(unit))
            && again.steps.iter().any(|s| s.sends())
            && lacks.contains(&(project, branch.clone()))
        {
            again.clash = Some(format!("version of {branch}"));
        }
    }
    all
}

/// Whether `shelf` is one of the branches `held` there.
fn is_held(shelf: &Shelf, held: &BTreeSet<String>) -> bool {
    matches!(shelf, Shelf::Home(path) if held.contains(path))
}

/// The steps of a unit that is only a copy there.
fn copied(
    unit: &Unit,
    there: &[Option<String>],
    before: &Before,
    held: &BTreeSet<String>,
) -> Again {
    let mut again = Again::default();
    for (item, there) in unit.items.iter().zip(there) {
        let step = match (sent(item, before), there) {
            (_, there) if in_the_way(item, there.as_ref()) => {
                again.old = true;
                Some(Step::Left)
            }
            // It was removed there.
            (Some(sent), None) if sent.checked => Some(Step::Left),
            (Some(sent), Some(print)) if looked_at(&item.shelf) && *print != item.becomes => {
                if sent.checked && sent.was == item.was {
                    Some(Step::Left)
                } else {
                    again.looked.push((item.shelf.clone(), print.clone()));
                    Some(Step::Renew)
                }
            }
            _ => step(item, there.as_deref(), before.get(&item.shelf).copied()),
        };
        match step {
            Some(Step::Place | Step::Renew) if is_held(&item.shelf, held) => {
                again.held = true;
                again.steps.push(Step::Left);
            }
            Some(step) => again.steps.push(step),
            None if again.clash.is_none() => again.clash = Some(item.shelf.shown()),
            None => {}
        }
    }
    again
}
