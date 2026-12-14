//! The app cases of `mesa skills` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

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
