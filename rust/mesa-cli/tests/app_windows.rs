//! The app cases of `mesa windows` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn windows_help() {
    case("windows-help", &["windows", "--help"], 0);
}

#[test]
fn windows_json() {
    case("windows-json", &["windows", "--json"], 0);
}

#[test]
fn windows_project_json() {
    case(
        "windows-project-json",
        &["windows", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn windows_text() {
    case("windows-text", &["windows"], 0);
}
