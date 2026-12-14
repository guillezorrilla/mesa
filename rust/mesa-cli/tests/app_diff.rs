//! The app cases of `mesa diff` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn diff_base_json() {
    case(
        "diff-base-json",
        &["diff", "b2c3d4e5", "--base", "main", "--json"],
        3,
    );
}

#[test]
fn diff_help() {
    case("diff-help", &["diff", "--help"], 0);
}

#[test]
fn diff_json() {
    case("diff-json", &["diff", "b2c3d4e5", "--json"], 3);
}
