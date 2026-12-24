//! What a later run of a move does with what an earlier one sent: a person may have used it there since, and
//! what they did is not taken back.

use std::collections::{BTreeMap, BTreeSet};

use super::arrive::passing;
use crate::profile::moves::item::{Item, Shelf, Unit};
use crate::profile::moves::journal::Kept;
use crate::profile::moves::plan::{Step, step};
use crate::profile::moves::shelves::home;
use crate::shared::hash::sha256;

pub(super) type Before<'a> = BTreeMap<&'a Shelf, &'a Kept>;
/// The worktrees the machine has, and what each is on (wire.rs `Seen`).
pub(super) type Worktrees = BTreeMap<String, String>;

#[derive(Default)]
pub(super) struct Again {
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

/// Whether git writes `item` when someone only looks at the repository.
pub(super) fn looked_at(shelf: &Shelf) -> bool {
    matches!(shelf, Shelf::Home(path) if passing(path))
}

/// The files of a merge or rebase that were sent for `unit`, and that this Mac has no more.
pub(super) fn ended<'a>(unit: &Unit, before: &Before<'a>) -> Vec<&'a Shelf> {
    const HEADS: [&str; 3] = ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD"];
    const FOLDERS: [&str; 3] = ["/rebase-merge/", "/rebase-apply/", "/sequencer/"];
    let key = unit.key();
    let items: BTreeSet<&Shelf> = unit.items.iter().map(|item| &item.shelf).collect();
    let of = |shelf: &Shelf| {
        matches!(shelf, Shelf::Home(path) if path.split_once("/.git/").is_some_and(|(_, rel)| {
            HEADS.iter().any(|head| rel.ends_with(head)) || FOLDERS.iter().any(|f| format!("/{rel}").contains(f))
        }))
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
    let of = matches!(&item.shelf, Shelf::Home(path) if path.split_once("/.git/").is_some_and(|(_, rel)| {
        let rel = rel.strip_prefix("logs/").unwrap_or(rel);
        rel.starts_with("refs/") && !rel.starts_with("refs/heads/")
    }));
    of && item.becomes != home::FOLDER
        && there.is_some_and(|there| there == home::FOLDER || there == home::OTHER)
}

/// Whether `unit` was gone on with there since a copy of it was checked. `worktrees` are the ones the
/// machine has, by their folder in the repository.
fn used(unit: &Unit, there: &[Option<String>], before: &Before, worktrees: &Worktrees) -> bool {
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
        let came = |shelf: &&&Shelf| matches!(shelf, Shelf::Home(path) if path.starts_with(&format!("{worktree}/")));
        unit.items
            .iter()
            .any(|item| matches!(&item.shelf, Shelf::Home(path) if *path == of))
            && before.keys().find(came).is_none()
    };
    changed || worktrees.keys().any(own)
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
pub(super) fn steps(
    goes: &[Unit],
    there: &[&[Option<String>]],
    before: &Before,
    needs: &BTreeMap<String, Vec<String>>,
    there_are: &Worktrees,
) -> Vec<Again> {
    let project = |unit: &Unit| needs.get(&unit.key())?.first().cloned();
    let mut gone_on: BTreeSet<String> = BTreeSet::new();
    for (unit, there) in goes.iter().zip(there) {
        if used(unit, there, before, there_are) {
            gone_on.insert(unit.key());
            // A worktree shares its project's branches.
            if unit.kind == "worktree" {
                gone_on.extend(project(unit));
            }
        }
    }
    let mut branches: BTreeMap<String, Vec<String>> = BTreeMap::new();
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
    let mut lacks: BTreeSet<(String, String)> = BTreeSet::new();
    let mut all: Vec<Again> = Vec::new();
    for (unit, there) in goes.iter().zip(there) {
        let key = unit.key();
        if !gone_on.contains(&key) {
            all.push(copied(unit, there, before, &held));
            continue;
        }
        let wanted = branches.get(&key).map(Vec::as_slice).unwrap_or_default();
        let (again, came) = left(unit, there, before, (wanted, &held));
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
            && again
                .steps
                .iter()
                .any(|s| matches!(s, Step::Place | Step::Renew))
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

/// The steps of a project or worktree that is the machine's by now, and the ones of `wanted` it has then:
/// it gets the commits it lacks and those branches, unless they changed there or are checked out there. The rest stays as it is there.
fn left(
    unit: &Unit,
    there: &[Option<String>],
    before: &Before,
    (wanted, held): (&[String], &BTreeSet<String>),
) -> (Again, BTreeSet<String>) {
    // Of the project's own repository, not of one inside it.
    let to = unit.items.iter().find_map(|item| match &item.shelf {
        Shelf::Home(path) => path.strip_suffix("/.git/HEAD"),
        _ => None,
    });
    let to = unit.items.iter().fold(to, |to, item| match &item.shelf {
        Shelf::Home(path) => match (to, path.strip_suffix("/.git/HEAD")) {
            (Some(to), Some(other)) if other.len() < to.len() => Some(other),
            _ => to,
        },
        _ => to,
    });
    let own = |item: &Item| match &item.shelf {
        Shelf::Home(path) => path
            .strip_prefix(to?)?
            .strip_prefix("/.git/")
            .map(str::to_owned),
        _ => None,
    };
    // shortcut: a session's branch that git packed there under the same name is hidden by the one that
    // comes, ask the machine for its packed names if people ever name those themselves.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A file: its path, the print it went as, whether that was checked, and its prints here and there.
    type File<'a> = (&'a str, &'a str, bool, &'a str, &'a str);

    fn unit(kind: &'static str, files: &[File]) -> Unit {
        let mut unit = Unit::new(kind, "tide", "tide");
        unit.items = files
            .iter()
            .map(|f| Item {
                shelf: Shelf::Home(f.0.into()),
                was: f.3.into(),
                becomes: f.3.into(),
                next: Some(b"ref: refs/heads/kelp\n".to_vec()),
                source: None,
            })
            .collect();
        unit
    }

    fn of(project: &[File], worktree: &[File]) -> Vec<Again> {
        beside(project, worktree, &Worktrees::new())
    }

    fn beside(project: &[File], worktree: &[File], worktrees: &Worktrees) -> Vec<Again> {
        let kept = |unit: &str, f: &File| Kept {
            unit: unit.into(),
            title: "tide".into(),
            shelf: Shelf::Home(f.0.into()),
            was: f.1.into(),
            becomes: f.1.into(),
            ours: true,
            over: Vec::new(),
            checked: f.2,
        };
        let went = |unit: &'static str, files: &[File]| -> Vec<Kept> {
            let files = files.iter().filter(|f| !f.1.is_empty());
            files.map(|f| kept(unit, f)).collect()
        };
        let went = [
            went("project:tide", project),
            went("worktree:tide", worktree),
        ]
        .concat();
        let there = |files: &[File]| -> Vec<Option<String>> {
            let print = |f: &File| Some(f.4.to_owned()).filter(|p| !p.is_empty());
            files.iter().map(print).collect()
        };
        let needs = [("worktree:tide".to_owned(), vec!["project:tide".to_owned()])].into();
        steps(
            &[unit("project", project), unit("worktree", worktree)],
            &[&there(project), &there(worktree)],
            &went.iter().map(|k| (&k.shelf, k)).collect(),
            &needs,
            worktrees,
        )
    }

    const LEFT: Step = Step::Left;
    const KELP: File = ("tide/.git/worktrees/k/HEAD", "", false, "1", "");

    #[test]
    fn a_project_nobody_used_there_is_brought_up_to_date() {
        let again = &of(
            &[
                ("tide/a.txt", "1", true, "2", "1"),
                ("tide/b.txt", "", true, "1", ""),
                ("tide/.git/index", "1", true, "2", "looked"),
                // Cut off, and looked at before it went on.
                ("tide/in/.git/index", "2", false, "2", "looked"),
            ],
            &[],
        )[0];
        let renew = Step::Renew;
        assert_eq!(again.steps, [renew, Step::Place, renew, renew]);
        assert_eq!(again.looked.len(), 2);
        assert!(!again.behind && again.clash.is_none());
    }

    #[test]
    fn a_project_that_was_used_there_gets_only_what_takes_nothing_back() {
        let main = &sha256(b"ref: refs/heads/main\n");
        let project = [
            (
                "tide/.git/HEAD",
                main.as_str(),
                true,
                main.as_str(),
                main.as_str(),
            ),
            // Packed there, with a commit of its own.
            ("tide/.git/refs/heads/main", "1", true, "1", ""),
            ("tide/.git/refs/heads/reef", "1", true, "2", "1"),
            ("tide/.git/refs/heads/kelp", "1", true, "2", "1"),
            ("tide/.git/objects/aa/1", "", true, "1", ""),
            // Of a run that was cut off.
            ("tide/.git/objects/aa/2", "1", false, "1", ""),
            ("tide/.git/index", "1", true, "2", "3"),
            ("tide/a.txt", "1", true, "2", "1"),
            ("tide/in/.git/refs/heads/kelp", "1", true, "2", "1"),
        ];
        let again = of(&project, &[KELP]);
        let (place, renew) = (Step::Place, Step::Renew);
        assert_eq!(
            again[0].steps,
            [
                Step::There,
                LEFT,
                LEFT,
                renew,
                place,
                place,
                LEFT,
                LEFT,
                LEFT
            ]
        );
        assert!(again[0].behind && again[1].clash.is_none());
        // Without a worktree on it no branch goes.
        assert_eq!(of(&project, &[])[0].steps[3], LEFT);
    }

    #[test]
    fn a_copy_that_was_cut_off_does_not_block_a_project() {
        let mut files = [
            ("tide/a.txt", "1", true, "1", "changed there"),
            ("tide/b.txt", "2", false, "2", ""),
        ];
        assert_eq!(of(&files, &[])[0].steps, [LEFT, LEFT]);
        // Nobody used it: the rest comes, also when a branch was deleted here.
        files[0].4 = "1";
        assert_eq!(of(&files, &[])[0].steps, [Step::There, Step::Place]);
        // Both sides made the same file.
        let both = [
            ("tide/a.txt", "1", true, "1", "1"),
            ("tide/.git/logs/x", "", false, "2", "3"),
        ];
        let again = of(&both, &[]);
        assert!(again[0].clash.is_none() && again[0].behind);
    }

    #[test]
    fn a_branch_does_not_move_under_a_worktree_that_stays_as_it_is() {
        let on = |name: &str| {
            let at = format!("tide/.git/worktrees/{name}");
            Worktrees::from([(at, "ref: refs/heads/kelp".to_owned())])
        };
        let project = [
            ("tide/.git/HEAD", "m", true, "m", "m"),
            ("tide/.git/refs/heads/kelp", "1", true, "2", "1"),
            ("tide/.git/logs/refs/heads/kelp", "1", true, "2", "1"),
            // Of an earlier run, so the machine did not make the worktree.
            ("tide/.git/worktrees/k/HEAD", "1", true, "1", "1"),
        ];
        // Its session runs on the Mac again.
        let again = beside(&project, &[], &on("k"));
        assert_eq!(again[0].steps, [Step::There, LEFT, LEFT, Step::There]);
        assert!(again[0].held && !again[0].behind);
        // It goes along, so both are new.
        let renew = Step::Renew;
        let again = beside(&project[..3], &[KELP], &on("k"));
        assert_eq!(again[0].steps[1..], [renew, renew]);
        // Another there is on it.
        let again = beside(&project[..3], &[KELP], &on("made"));
        assert_eq!(again[0].steps[1..], [LEFT, LEFT]);
        assert!(again[1].clash.is_some());
    }

    #[test]
    fn an_older_fetched_branch_in_the_way_does_not_stop_a_project() {
        let project = [
            ("tide/a.txt", "1", true, "2", "1"),
            (
                "tide/.git/refs/remotes/origin/kelp/two",
                "",
                false,
                "1",
                home::OTHER,
            ),
            (
                "tide/.git/refs/remotes/origin/reef",
                "",
                false,
                "1",
                home::FOLDER,
            ),
        ];
        let again = &of(&project, &[])[0];
        assert_eq!(again.steps, [Step::Renew, LEFT, LEFT]);
        assert!(again.old && !again.behind && again.clash.is_none());
    }

    #[test]
    fn a_worktree_stays_when_its_branch_is_another_one_there() {
        let again = of(
            &[("tide/.git/refs/heads/kelp", "1", true, "2", "made there")],
            &[KELP],
        );
        assert_eq!(again[0].steps, [LEFT]);
        assert!(again[1].clash.as_ref().unwrap().contains("kelp"));
        // One that was used there keeps its files, and its project the branch.
        let again = of(
            &[("tide/.git/refs/heads/kelp", "1", true, "2", "1")],
            &[
                ("tide/.git/worktrees/k/HEAD", "1", true, "1", "1"),
                ("tide/.git/worktrees/k/index", "1", true, "2", "3"),
                ("k/a.txt", "1", true, "2", "changed there"),
            ],
        );
        assert_eq!(again[0].steps, [LEFT]);
        assert_eq!(again[1].steps, [Step::There, LEFT, LEFT]);
    }
}
