use super::*;
use crate::profile::moves::item::Item;
use crate::shared::hash::sha256;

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
        unit: Key::typed(unit),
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
    let needs = [(Key::new("worktree", "tide"), vec![Key::project("tide")])].into();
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
