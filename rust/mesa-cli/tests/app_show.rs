//! The app cases of `mesa show` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_030_show() {
    case("example-030-show", &["show", "b2c3d4e5", "--json"], 3);
}

#[test]
fn example_047_show() {
    case(
        "example-047-show",
        &["show", "$MESA_SESSION_ID", "--json"],
        3,
    );
}

#[test]
fn show_foreign_json() {
    case("show-foreign-json", &["show", "ext-4242", "--json"], 3);
}

#[test]
fn show_help() {
    case("show-help", &["show", "--help"], 0);
}

#[test]
fn show_malformed() {
    case("show-malformed", &["show", "NOPE"], 3);
}

#[test]
fn show_missing_json() {
    case("show-missing-json", &["show", "--json"], 2);
}

#[test]
fn show_missing() {
    case("show-missing", &["show"], 2);
}
