//! The app cases of `mesa skills` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};

#[test]
fn skills_list_help() {
    case("skills-list-help", &["skills", "list", "--help"], 0);
}

#[test]
fn skills_list_json() {
    case("skills-list-json", &["skills", "list", "--json"], 0);
}

#[test]
fn skills_list_project_json() {
    case(
        "skills-list-project-json",
        &["skills", "list", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn skills_read_help() {
    case("skills-read-help", &["skills", "read", "--help"], 0);
}

#[test]
fn skills_read_json() {
    case("skills-read-json", &["skills", "read", "x", "--json"], 3);
}

#[test]
fn skills_read_unknown_json() {
    case(
        "skills-read-unknown-json",
        &["skills", "read", "x", "--json"],
        3,
    );
}

#[test]
fn skills_set_help() {
    case("skills-set-help", &["skills", "set", "--help"], 0);
}

#[test]
fn skills_set_json() {
    case(
        "skills-set-json",
        &[
            "skills",
            "set",
            "lantern-cove",
            "x",
            "--enabled",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn skills_sync_help() {
    case("skills-sync-help", &["skills", "sync", "--help"], 0);
}

#[test]
fn skills_sync_json() {
    case(
        "skills-sync-json",
        &["skills", "sync", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn skills_sync_unknown_json() {
    case(
        "skills-sync-unknown-json",
        &["skills", "sync", "nope", "--json"],
        3,
    );
}

#[test]
fn skills_write_help() {
    case("skills-write-help", &["skills", "write", "--help"], 0);
}

#[test]
fn skills_write_json() {
    case(
        "skills-write-json",
        &[
            "skills",
            "write",
            "x",
            "--text",
            "x",
            "--revision",
            "x",
            "--json",
        ],
        3,
    );
}

#[test]
fn skills_write_unknown_text() {
    case(
        "skills-write-unknown-text",
        &["skills", "write", "x", "--text", "y"],
        2,
    );
}

/// Just after an update the library on disk is the old one: mesa processes that start together each
/// read the new one whole, never one that another is replacing.
#[test]
fn processes_started_together_after_an_update_read_the_skills_whole() {
    let live = Live::new();
    let list = || live.said(&["skills", "list", "--json"], "", &[]);
    let whole = list();
    assert_eq!(whole["ok"], true, "{whole}");
    for _ in 0..15 {
        live.write(".mesa/.skills/.version", "an older one");
        std::thread::scope(|scope| {
            let started: Vec<_> = (0..6).map(|_| scope.spawn(list)).collect();
            for one in started {
                assert_eq!(one.join().unwrap(), whole);
            }
        });
    }
}
