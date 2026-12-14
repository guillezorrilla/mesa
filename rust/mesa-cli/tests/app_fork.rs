//! The app cases of `mesa fork` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn fork_help() {
    case("fork-help", &["fork", "--help"], 0);
}

#[test]
fn fork_json() {
    case("fork-json", &["fork", "b2c3d4e5", "--json"], 3);
}

#[test]
fn fork_no_profile_json() {
    case(
        "fork-no-profile-json",
        &["--profile", "work", "fork", "b2c3d4e5", "--json"],
        3,
    );
}
