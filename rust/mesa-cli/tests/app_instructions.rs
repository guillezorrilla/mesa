//! The app cases of `mesa instructions` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn instructions_list_help() {
    case(
        "instructions-list-help",
        &["instructions", "list", "--help"],
        0,
    );
}

#[test]
fn instructions_list_json() {
    case(
        "instructions-list-json",
        &["instructions", "list", "--json"],
        0,
    );
}

#[test]
fn instructions_list_project_json() {
    case(
        "instructions-list-project-json",
        &[
            "instructions",
            "list",
            "--project",
            "lantern-cove",
            "--json",
        ],
        0,
    );
}

#[test]
fn instructions_list_project_text() {
    case(
        "instructions-list-project-text",
        &["instructions", "list", "--project", "lantern-cove"],
        0,
    );
}

#[test]
fn instructions_list_text() {
    case("instructions-list-text", &["instructions", "list"], 0);
}

#[test]
fn instructions_read_help() {
    case(
        "instructions-read-help",
        &["instructions", "read", "--help"],
        0,
    );
}

#[test]
fn instructions_read_json() {
    case(
        "instructions-read-json",
        &["instructions", "read", "x", "--json"],
        3,
    );
}

#[test]
fn instructions_read_unknown_text() {
    case(
        "instructions-read-unknown-text",
        &["instructions", "read", "x"],
        3,
    );
}

#[test]
fn instructions_write_help() {
    case(
        "instructions-write-help",
        &["instructions", "write", "--help"],
        0,
    );
}

#[test]
fn instructions_write_json() {
    case(
        "instructions-write-json",
        &[
            "instructions",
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
