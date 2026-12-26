//! The projects and worktrees that a person went on with there: how they are known, and what those still get.

use std::collections::BTreeSet;

use super::{Again, Before, Worktrees, in_the_way, is_held, sent};
use crate::profile::moves::item::{Item, Shelf, Unit};
use crate::profile::moves::machine::in_git::looked_at;
use crate::profile::moves::step::Step;
use crate::shared::hash::sha256;

/// Whether `unit` was gone on with there since a copy of it was checked. `worktrees` are the ones the
/// machine has, by their folder in the repository.
pub(super) fn used(
    unit: &Unit,
    there: &[Option<String>],
    before: &Before,
    worktrees: &Worktrees,
) -> bool {
    let all = || {
        let all = unit.items.iter().zip(there);
        all.filter(|(item, there)| !looked_at(&item.shelf) && !in_the_way(item, there.as_ref()))
    };
    let was = |item: &Item| sent(item, before).is_some_and(|sent| sent.checked);
    if !["project", "worktree"].contains(&unit.kind) || !all().any(|(item, _)| was(item)) {
        return false;
    }
    let changed = all().any(|(item, there)| match (sent(item, before), there) {
        (_, Some(there)) if *there == item.becomes => false,
        (Some(sent), Some(there)) => *there != sent.becomes && !sent.over.contains(there),
        // One that a cut-off run did not get to was never there.
        (Some(sent), None) => sent.checked || !sent.over.is_empty(),
        (None, there) => there.is_some(),
    });
    // A session there has a worktree of its own, on a branch that may not move under it.
    let own = |worktree: &String| {
        let Some((to, _)) = worktree.split_once("/.git/") else {
            return false;
        };
        let of = format!("{to}/.git/HEAD");
        let below = format!("{worktree}/");
        let came = |shelf: &&&Shelf| matches!(shelf, Shelf::Home(path) if path.starts_with(&below));
        unit.items
            .iter()
            .any(|item| matches!(&item.shelf, Shelf::Home(path) if *path == of))
            && before.keys().find(came).is_none()
    };
    changed || worktrees.keys().any(own)
}

/// The steps of a project or worktree that is the machine's by now, and the ones of `wanted` it has then:
/// it gets the commits it lacks and those branches, unless they changed there or are checked out there. The rest stays as it is there.
pub(super) fn left(
    unit: &Unit,
    there: &[Option<String>],
    before: &Before,
    (wanted, held): (&[String], &BTreeSet<String>),
) -> (Again, BTreeSet<String>) {
    // Of the project's own repository, not of one inside it.
    let heads = unit.items.iter().filter_map(|item| match &item.shelf {
        Shelf::Home(path) => path.strip_suffix("/.git/HEAD"),
        _ => None,
    });
    let to = heads.min_by_key(|to| to.len());
    let own = |item: &Item| match &item.shelf {
        Shelf::Home(path) => path
            .strip_prefix(to?)?
            .strip_prefix("/.git/")
            .map(str::to_owned),
        _ => None,
    };
    let all = || unit.items.iter().zip(there);
    let head = all().find(|(item, _)| own(item).as_deref() == Some("HEAD"));
    let head = head.and_then(|(_, there)| there.clone());
    let out =
        |branch: &str| head.as_deref() == Some(&*sha256(format!("ref: {branch}\n").as_bytes()));
    let mut again = Again::default();
    let mut came = BTreeSet::new();
    for (item, there) in all() {
        let name = own(item).unwrap_or_default();
        let branch = name.strip_prefix("logs/").unwrap_or(&name);
        let goes =
            wanted.iter().any(|w| w == branch) && !out(branch) && !is_held(&item.shelf, held);
        let sent = sent(item, before);
        // shortcut: a session's branch that git packed there under the same name is hidden by the one that
        // comes, ask the machine for its packed names if people ever name those themselves.
        let is_new = there.is_none() && sent.is_none_or(|sent| !sent.checked);
        let as_sent = there.as_ref().is_some_and(|there| {
            sent.is_some_and(|sent| *there == sent.becomes || sent.over.contains(there))
        });
        let step = match there {
            Some(there) if *there == item.becomes => Step::There,
            _ if is_new && (goes || name.starts_with("objects/")) => Step::Place,
            _ if goes && as_sent => Step::Renew,
            _ => {
                again.behind |=
                    !looked_at(&item.shelf) && sent.is_none_or(|sent| sent.was != item.was);
                Step::Left
            }
        };
        if step != Step::Left && name.starts_with("refs/") {
            came.insert(name);
        }
        again.steps.push(step);
    }
    (again, came)
}
