//! The app cases of a move to a machine that is run again after the machine was used (ADR-0051).

use crate::common;

use std::path::Path;

use common::machine_moves::{MOVE, git, go, odd, two, why, worktree};
use common::message;
use common::moves::{ended, keys};
use serde_json::json;

#[test]
fn a_later_copy_takes_nothing_back_that_was_done_there() {
    let two = two();
    go(&two, &[]);
    let (here, there) = (odd(&two.mac), odd(&two.there));
    git(&there, &["commit", "-qam", "Made there"]);
    git(&there, &["gc", "-q"]);
    std::fs::remove_file(there.join("run.sh")).unwrap();
    let made = git(&there, &["rev-parse", "main"]);
    // Here the project and the branch of a session go on too.
    std::fs::write(here.join("mesa.yaml"), "name: odd\n# here\n").unwrap();
    git(&here, &["commit", "-qm", "Made here", "mesa.yaml"]);
    // A session that ran at the first copy has ended since, on a branch of its own.
    let reef = two
        .mac
        .home
        .join(".mesa/default/worktrees/odd/session-reef");
    let args = ["worktree", "add", "-q", "-b", "session/reef"];
    git(&here, &[&args[..], &[reef.to_str().unwrap()]].concat());
    std::fs::write(reef.join("reef.txt"), "reef\n").unwrap();
    git(&reef, &["add", "."]);
    git(&reef, &["commit", "-qm", "Reef"]);
    let own = json!({"path": reef, "branch": "session/reef"});
    ended(
        &two.mac,
        "aa000003",
        "odd",
        json!({"goal": "Reef", "worktree": own}),
    );
    git(&here, &["branch", "other"]);
    let data = go(&two, &[]);
    assert!(why(&data, "careful", "project:odd").contains("went on since"));
    assert_eq!(keys(&data, "clashes"), Vec::<String>::new());
    assert_eq!(git(&there, &["rev-parse", "main"]), made);
    assert!(!there.join("run.sh").exists());
    assert!(
        !two.there
            .read("code/two words; touch x/mesa.yaml")
            .contains("here")
    );
    let came = two
        .there
        .home
        .join(".mesa/default/worktrees/odd/session-reef");
    let head = |dir: &Path| git(dir, &["rev-parse", "HEAD"]);
    assert_eq!(head(&came), head(&reef));
    assert_eq!(git(&came, &["status", "--porcelain"]), "");
    assert!(!git(&there, &["branch"]).contains("other"));
    git(&there, &["fsck", "--full"]);
}

#[test]
fn a_project_that_was_only_looked_at_there_is_brought_up_to_date() {
    let two = two();
    go(&two, &[]);
    let (here, there) = (odd(&two.mac), odd(&two.there));
    // Has git write its index there.
    let notes = there.join("notes.txt");
    std::fs::write(&notes, std::fs::read(&notes).unwrap()).unwrap();
    git(&there, &["status"]);
    git(&here, &["commit", "-qam", "Made here"]);
    git(&here, &["gc", "-q"]);
    let data = go(&two, &[]);
    assert_eq!(keys(&data, "clashes"), Vec::<String>::new());
    let head = |dir: &Path| git(dir, &["rev-parse", "HEAD"]);
    assert_eq!(head(&here), head(&there));
    assert_eq!(git(&there, &["diff", "--cached"]), "");
}

#[test]
fn a_branch_does_not_move_under_a_worktree_that_stays_as_it_is() {
    let two = two();
    go(&two, &[]);
    let (here, there) = (worktree(&two.mac), worktree(&two.there));
    let head = |dir: &Path| git(dir, &["rev-parse", "HEAD"]);
    let (before, looks) = (head(&there), git(&there, &["status", "--porcelain"]));
    // Its session is none that goes this time.
    let sessions = two.mac.home.join(".mesa/default/sessions");
    let all = std::fs::read_dir(&sessions).unwrap().flatten();
    for record in all.filter(|e| {
        std::fs::read_to_string(e.path()).is_ok_and(|text| text.contains("session-kelp"))
    }) {
        std::fs::remove_file(record.path()).unwrap();
    }
    git(&here, &["add", "."]);
    git(&here, &["commit", "-qm", "Made here"]);
    let data = go(&two, &[]);
    assert!(why(&data, "careful", "project:odd").contains("a branch in it does not go"));
    assert_ne!(head(&here), before);
    assert_eq!(head(&there), before);
    assert_eq!(git(&there, &["status", "--porcelain"]), looks);
}

#[test]
fn a_later_copy_brings_what_git_packed_and_is_not_stopped_by_a_new_name() {
    let two = two();
    let (here, there) = (odd(&two.mac), odd(&two.there));
    let fetched = ["update-ref", "refs/remotes/origin/main", "main"];
    git(&here, &fetched);
    let main = git(&here, &["rev-parse", "main"]);
    std::fs::write(here.join(".git/MERGE_HEAD"), &main).unwrap();
    go(&two, &[]);
    std::fs::remove_file(here.join(".git/MERGE_HEAD")).unwrap();
    git(&here, &["commit", "-qam", "Made here"]);
    git(&here, &fetched);
    git(&here, &["pack-refs", "--all"]);
    let data = go(&two, &[]);
    let at = |dir: &Path| git(dir, &["rev-parse", "origin/main", "main"]);
    assert_eq!(at(&here), at(&there));
    assert!(why(&data, "careful", "project:odd").contains("still open on tide"));
    // What is fetched has a name now that goes through the one before.
    git(&here, &["update-ref", "-d", "refs/remotes/origin/main"]);
    git(
        &here,
        &["update-ref", "refs/remotes/origin/main/two", "main"],
    );
    std::fs::write(here.join("mesa.yaml"), "name: odd\n# here\n").unwrap();
    let data = go(&two, &[]);
    assert!(why(&data, "careful", "project:odd").contains("git fetch --prune"));
    assert!(
        two.there
            .read("code/two words; touch x/mesa.yaml")
            .contains("here")
    );
    // A folder takes the place of a file that went.
    std::fs::remove_file(here.join("run.sh")).unwrap();
    std::fs::create_dir(here.join("run.sh")).unwrap();
    std::fs::write(here.join("run.sh/new.txt"), "new\n").unwrap();
    let data = go(&two, &[]);
    assert!(why(&data, "careful", "project:odd").contains("does not go"));
    assert!(there.join("run.sh").is_file());
}

#[test]
fn two_projects_that_would_share_a_folder_do_not_mix() {
    let two = two();
    // One in the home folder and one outside it, which gets a folder of its name there.
    let outside = two.mac.home.parent().unwrap().join("reef");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("outside.txt"), "outside\n").unwrap();
    two.mac.write("reef/inside.txt", "inside\n");
    let mut registry = two.mac.read(".mesa/default/registry.yaml");
    for (name, path) in [("reef-a", two.mac.home.join("reef")), ("reef-b", outside)] {
        registry += &format!("  - name: {name}\n    path: \"{}\"\n", path.display());
    }
    two.mac.write(".mesa/default/registry.yaml", &registry);
    for _ in 0..2 {
        let data = go(&two, &[]);
        assert_eq!(keys(&data, "clashes"), ["project:reef-b"]);
        assert!(two.there.home.join("reef/inside.txt").exists());
        assert!(!two.there.home.join("reef/outside.txt").exists());
    }
}

#[test]
fn a_name_does_not_reach_the_terminal_as_a_command() {
    let two = two();
    std::fs::write(odd(&two.mac).join("a\u{1b}[2Jb\n.pem"), "x\n").unwrap();
    let args = ["machines", "move", "tide", "--dry-run"];
    let (_, said, _) = two.mac.run(&args, "", &[]);
    assert!(
        !said.contains('\u{1b}') && said.contains("a[2Jb .pem"),
        "{said}"
    );
    // Nor does a session reach the machine's end of a move, wherever the flags stand.
    let ask = r#"{"do":"look","folders":[]}"#;
    let args = [
        "--machine",
        "tide",
        "--profile",
        "default",
        "machines",
        "arrive",
        "--json",
    ];
    let said = two.mac.said(&args, ask, &[]);
    assert!(message(&said).contains("without --machine"), "{said}");
}

#[test]
fn a_large_file_goes_on_where_it_was_cut_off() {
    let two = two();
    let large: Vec<u8> = (0..9_000_000u32)
        .map(|n| (n.wrapping_mul(n) >> 7) as u8)
        .collect();
    std::fs::write(odd(&two.mac).join("large.bin"), &large).unwrap();
    let part = || {
        let all = std::fs::read_dir(two.there.home.join(".mesa/default/moves"));
        let all = all.into_iter().flatten().flatten();
        let mut all = all.filter(|e| e.path().extension().is_some_and(|e| e == "part"));
        all.next().map_or(0, |e| e.metadata().unwrap().len())
    };
    let mut parts = vec![0];
    // From just before the large file's turn: each round copies the rest again.
    for lines in 18..60 {
        two.mode(&format!("cut{lines}"));
        if two.mac.said(&MOVE, "", &[])["ok"] == true {
            break;
        }
        let now = part();
        let placed = odd(&two.there).join("large.bin").exists();
        assert!(
            placed || now >= *parts.last().unwrap(),
            "{now} after {parts:?}"
        );
        parts.push(now);
        // Cut off twice in the middle of it.
        if parts.iter().filter(|n| **n > 0).count() > 1 {
            break;
        }
    }
    two.answers();
    go(&two, &[]);
    assert!(parts.iter().any(|n| *n > 0), "{parts:?}");
    assert!(std::fs::read(odd(&two.there).join("large.bin")).unwrap() == large);
    assert_eq!(part(), 0);
}
