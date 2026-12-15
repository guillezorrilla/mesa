//! The app cases of `mesa check` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn check_help() {
    case("check-help", &["check", "--help"], 0);
}

#[test]
fn check_json() {
    case("check-json", &["check", "lantern-cove", "--json"], 2);
}

#[test]
fn check_unknown_json() {
    case("check-unknown-json", &["check", "nope", "--json"], 3);
}

#[test]
fn example_045_check() {
    case("example-045-check", &["check", "lantern-cove"], 2);
}
