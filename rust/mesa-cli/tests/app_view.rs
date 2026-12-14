//! The app cases of `mesa view` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn view_help() {
    case("view-help", &["view", "--help"], 0);
}

#[test]
fn view_json() {
    case("view-json", &["view", "lantern-cove", "--json"], 2);
}

#[test]
fn view_no_terminal_json() {
    case(
        "view-no-terminal-json",
        &["view", "lantern-cove", "--json"],
        2,
    );
}
