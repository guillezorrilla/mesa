//! What a copy to a machine does with each unit, for what the machine has of it.

use std::collections::BTreeMap;

use super::Gathered;
use crate::cli::output::Failure;
use crate::profile::moves::item::{Shelf, Unit};
use crate::profile::moves::journal::Journal;
use crate::profile::moves::key::Key;
use crate::profile::moves::machine::again::{self, Again, Before, Worktrees};
use crate::profile::moves::machine::there::There;

impl Gathered<'_> {
    /// The steps of each unit that goes. One that the machine has another version of stays, and so does what
    /// needs it.
    pub(in crate::profile::moves::machine) fn stepped(
        &mut self,
        there: &mut There,
        journal: Option<&Journal>,
        worktrees: &Worktrees,
    ) -> Result<Vec<Again>, Failure> {
        loop {
            let found = steps(there, &self.sorted.goes, journal, (&self.needs, worktrees))?;
            let clashes: BTreeMap<Key, String> = self
                .sorted
                .goes
                .iter()
                .zip(&found)
                .filter_map(|(unit, again)| {
                    let name = again.clash.as_ref()?;
                    Some((unit.key(), format!("there is another {name} there already")))
                })
                .collect();
            if clashes.is_empty() {
                return Ok(found);
            }
            let goes = std::mem::take(&mut self.sorted.goes);
            for unit in goes {
                match clashes.get(&unit.key()) {
                    Some(why) => self.sorted.clashes.push((unit, why.clone())),
                    None => self.sorted.goes.push(unit),
                }
            }
            self.settle();
        }
    }
}

/// What to do with each unit, for what the machine has of it.
fn steps(
    there: &mut There,
    goes: &[Unit],
    before: Option<&Journal>,
    (needs, worktrees): (&BTreeMap<Key, Vec<Key>>, &Worktrees),
) -> Result<Vec<Again>, Failure> {
    let kept = before.into_iter().flat_map(|j| &j.kept);
    let kept: Before = kept.map(|kept| (&kept.shelf, kept)).collect();
    let shelves: Vec<Shelf> = goes
        .iter()
        .flat_map(|u| &u.items)
        .map(|i| i.shelf.clone())
        .collect();
    let prints = there.prints(&shelves)?;
    let mut prints = prints.as_slice();
    let of = goes.iter().map(|unit| {
        let (own, rest) = prints.split_at(unit.items.len());
        prints = rest;
        own
    });
    let of: Vec<&[Option<String>]> = of.collect();
    let mut all = again::steps(goes, &of, &kept, needs, worktrees);
    // One that went on there has its own.
    for (unit, again) in goes.iter().zip(&mut all).filter(|(_, again)| !again.behind) {
        let ended: Vec<Shelf> = again::ended(unit, &kept).into_iter().cloned().collect();
        again.open = !ended.is_empty() && there.prints(&ended)?.iter().any(Option::is_some);
    }
    Ok(all)
}
