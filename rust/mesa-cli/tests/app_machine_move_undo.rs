//! The app cases of taking a move to a machine back, and of copying again after it or to a machine that was
//! made again (ADR-0051).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::machine_moves::{
    MOVE, UNDO, all, git, go, odd, row, same, set_up, two, undo, why, wiped,
};
use common::message;
use common::moves::{keys, tree};
use serde_json::json;

#[test]
fn undo_removes_what_came_and_leaves_what_changed_there() {
    let two = two();
    go(&two, &[]);
    let mac = all(&two.mac);
    // One session was gone on with, one project has a new file, and one note was edited.
    let record = two.there.read(".mesa/default/sessions/aa000002.json");
    two.there.write(
        ".mesa/default/sessions/aa000002.json",
        &record.replace("Kelp", "Kelp forest"),
    );
    two.there.write("code/tide-mill/new.txt", "new\n");
    two.there.write("vault/wiki/Lamp oil.md", "changed there\n");
    // Looking at a project is no change.
    git(&two.there.home.join("code/lantern-cove"), &["status"]);
    let data = undo(&two);
    assert_eq!(
        keys(&data, "stays"),
        [
            "project:odd",
            "project:tide-mill",
            "session:aa000002",
            "vault:notes",
            "worktree:.mesa/default/worktrees/odd/session-kelp"
        ]
    );
    assert!(why(&data, "stays", "project:tide-mill").contains("new.txt is new there"));
    assert!(why(&data, "stays", "project:odd").contains("needs it"));
    assert!(why(&data, "stays", "vault:notes").contains("Lamp oil.md"));
    assert!(!two.there.home.join("code/lantern-cove").exists());
    assert!(!two.there.home.join("vault/wiki/Boat list.md").exists());
    assert!(odd(&two.there).join("notes.txt").exists());
    let left = two.there.json(&["sessions", "--all", "--json"], &[])["data"].to_string();
    assert!(
        left.contains("aa000002") && !left.contains("aa000001"),
        "{left}"
    );
    same(&mac, &all(&two.mac));

    // Once the rest is as it came, it goes too.
    two.there
        .write(".mesa/default/sessions/aa000002.json", &record);
    std::fs::remove_file(two.there.home.join("code/tide-mill/new.txt")).unwrap();
    std::fs::remove_file(two.there.home.join("vault/wiki/Lamp oil.md")).unwrap();
    let data = undo(&two);
    assert_eq!(data["stays"], json!([]));
    for gone in [
        "code",
        ".claude/projects",
        ".mesa/default/vault-history.git",
    ] {
        assert!(
            tree(&two.there, gone).is_empty(),
            "{gone}: {:?}",
            tree(&two.there, gone)
        );
    }
    let said = two.mac.said(&UNDO, "", &[]);
    assert_eq!(said["error"]["code"], "not_found");

    // All of it can go again, the vault too.
    go(&two, &[]);
    for file in ["vault/wiki/Boat list.md", "vault/index.md", "vault/log.md"] {
        assert_eq!(two.there.read(file), two.mac.read(file), "{file}");
    }
}

#[test]
fn a_machine_made_again_under_its_name_gets_all_of_it() {
    let two = two();
    go(&two, &[]);
    wiped(&two);
    go(&two, &[]);
    // Also when Mesa was set up there before.
    wiped(&two);
    set_up(&two);
    go(&two, &[]);
    assert!(odd(&two.there).join("notes.txt").exists());
    assert!(two.there.home.join("vault/wiki/Boat list.md").exists());
    // Also when taking it back was cut off before: the undo ends, with nothing to remove.
    two.mode("cut4");
    assert_eq!(two.mac.said(&UNDO, "", &[])["ok"], false);
    two.answers();
    wiped(&two);
    assert_eq!(undo(&two)["stays"], json!([]));
    go(&two, &[]);
    assert!(odd(&two.there).join("notes.txt").exists());
    assert!(two.there.home.join("vault/wiki/Boat list.md").exists());
}

#[test]
fn a_vault_that_was_taken_back_in_part_is_filled_again() {
    let two = two();
    go(&two, &[]);
    two.there.write("vault/wiki/Lamp oil.md", "changed there\n");
    // An undo that was cut off is ended first: what it removed is not what a person removed.
    two.mode("cut4");
    assert_eq!(two.mac.said(&UNDO, "", &[])["ok"], false);
    two.answers();
    let said = two.mac.said(&MOVE, "", &[]);
    assert!(message(&said).contains("moves undo tide"), "{said}");
    undo(&two);
    assert!(!two.there.home.join("vault/wiki/Boat list.md").exists());
    let data = go(&two, &[]);
    assert_eq!(data["vault"]["state"], "goes", "{data}");
    for file in ["vault/wiki/Boat list.md", "vault/index.md"] {
        assert_eq!(two.there.read(file), two.mac.read(file), "{file}");
    }
    assert_eq!(two.there.read("vault/wiki/Lamp oil.md"), "changed there\n");
    // It is whole now: a note that is removed there stays removed.
    std::fs::remove_file(two.there.home.join("vault/wiki/Boat list.md")).unwrap();
    assert_eq!(go(&two, &[])["vault"]["state"], "there");
    assert!(!two.there.home.join("vault/wiki/Boat list.md").exists());
}

#[test]
fn undo_takes_back_a_later_copy_that_was_cut_off() {
    let two = two();
    go(&two, &[]);
    let here = odd(&two.mac);
    std::fs::write(here.join("mesa.yaml"), "name: odd\n# here\n").unwrap();
    let state = || {
        let row = row(&two);
        row["state"].as_str().unwrap().to_owned()
    };
    for lines in 1..40 {
        two.mode(&format!("cut{lines}"));
        assert_eq!(two.mac.said(&MOVE, "", &[])["ok"], false);
        if state() == "copying" {
            break;
        }
    }
    two.answers();
    assert_eq!(state(), "copying");
    let own = two.there.read("code/two words; touch x/mesa.yaml");
    assert!(!own.contains("here"), "it was cut off before that file");
    let data = undo(&two);
    assert!(!data["stays"].to_string().contains("project:odd"), "{data}");
    assert!(!odd(&two.there).exists());
}

#[test]
fn undo_leaves_a_project_whole_with_the_file_that_was_taken_along() {
    let two = two();
    go(&two, &["--take", "file:odd/.env"]);
    std::fs::write(odd(&two.there).join("new.txt"), "new\n").unwrap();
    let data = undo(&two);
    assert!(why(&data, "stays", "project:odd").contains("new.txt"));
    assert!(odd(&two.there).join(".env").exists());
    assert!(!two.there.home.join("code/lantern-cove").exists());
    // What went can be copied again.
    go(&two, &[]);
    assert!(two.there.home.join("code/lantern-cove/README.md").exists());
}
