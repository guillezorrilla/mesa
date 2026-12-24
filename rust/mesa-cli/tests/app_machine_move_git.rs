//! The app cases of a repository that arrives on a machine as git has it here (ADR-0051).
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::machine_moves::{git, go, odd, two, why};

const HISTORY: &str = "Mesa does not look for keys in it";

/// Adds the submodule `reef` to the project, cloned with `more`.
fn submodule(live: &common::Live, more: &[&str]) {
    let (odd, from) = (odd(live), live.home.join("elsewhere/reef"));
    std::fs::create_dir_all(&from).unwrap();
    git(&from, &["init", "-q", "--initial-branch=main"]);
    std::fs::write(from.join("a.txt"), "reef\n").unwrap();
    git(&from, &["add", "."]);
    git(&from, &["commit", "-qm", "Reef"]);
    let add = ["-c", "protocol.file.allow=always", "submodule", "add", "-q"];
    let from = from.to_str().unwrap();
    git(&odd, &[&add[..], more, &[from, "reef"]].concat());
    git(&odd, &["commit", "-qm", "Add the reef"]);
}

#[test]
fn a_submodule_that_was_never_initialised_arrives_as_its_empty_folder() {
    let two = two();
    submodule(&two.mac, &[]);
    git(&odd(&two.mac), &["submodule", "deinit", "-f", "reef"]);
    std::fs::remove_dir_all(odd(&two.mac).join(".git/modules/reef")).unwrap();
    go(&two, &[]);
    let there = odd(&two.there);
    assert!(there.join("reef").is_dir());
    let status = git(&there, &["status", "--porcelain"]);
    assert!(!status.contains("reef"), "{status}");
}

#[test]
fn a_submodule_with_objects_elsewhere_stays_and_is_named() {
    let two = two();
    let from = two.mac.home.join("elsewhere/reef");
    submodule(&two.mac, &["--reference", from.to_str().unwrap()]);
    let borrowed = ".git/modules/reef/objects/info/alternates";
    assert!(odd(&two.mac).join(borrowed).exists());
    let data = go(&two, &[]);
    assert!(why(&data, "stays", "file:odd: reef").contains("in another repository"));
    let there = odd(&two.there);
    assert!(!there.join(".git/modules/reef").exists());
    let status = git(&there, &["status", "--porcelain"]);
    assert!(!status.contains("reef"), "{status}");
}

#[test]
fn a_loose_name_that_ends_as_gits_examples_do_crosses() {
    let two = two();
    let here = odd(&two.mac);
    git(&here, &["branch", "tide.sample"]);
    git(&here, &["tag", "pool.sample"]);
    std::fs::write(here.join(".git/hooks/pre-push.sample"), "#!/bin/sh\n").unwrap();
    go(&two, &[]);
    let there = odd(&two.there);
    let names = git(&there, &["for-each-ref", "--format=%(refname)"]);
    assert!(names.contains("refs/heads/tide.sample"), "{names}");
    assert!(names.contains("refs/tags/pool.sample"), "{names}");
    assert!(!there.join(".git/hooks/pre-push.sample").exists());
}

#[test]
fn whether_this_macs_disk_tells_letters_apart_does_not_cross() {
    let two = two();
    git(&odd(&two.mac), &["config", "core.ignorecase", "true"]);
    go(&two, &[]);
    let config = std::fs::read_to_string(odd(&two.there).join(".git/config")).unwrap();
    assert!(!config.to_lowercase().contains("ignorecase"), "{config}");
}

#[test]
fn an_alias_that_may_hold_a_sign_in_stays_and_is_named() {
    let two = two();
    for (name, value) in [
        ("up", "push -u origin HEAD:tide"),
        ("by", "log --author=otter"),
        ("curl", "!curl -u otter:invented-1 https://code.example"),
        (
            "send",
            "!git push https://otter:invented-2@code.example/pool",
        ),
        ("mytoken", "!echo invented-3"),
    ] {
        git(&odd(&two.mac), &["config", &format!("alias.{name}"), value]);
    }
    let data = go(&two, &[]);
    let config = std::fs::read_to_string(odd(&two.there).join(".git/config")).unwrap();
    assert!(config.contains("push -u origin HEAD:tide"), "{config}");
    assert!(config.contains("log --author=otter"), "{config}");
    assert!(!config.contains("invented"), "{config}");
    assert!(!data.to_string().contains("invented"), "{data}");
    let stays = data["stays"].to_string();
    for name in ["alias.curl", "alias.send", "alias.mytoken"] {
        assert!(stays.contains(name), "{name}: {stays}");
    }
}

#[test]
fn a_person_is_told_of_the_git_history_before_the_copy() {
    let two = two();
    let (_, _, said) = two.mac.run(&["machines", "move", "tide", "--yes"], "", &[]);
    assert!(said.contains(HISTORY), "{said}");
}
