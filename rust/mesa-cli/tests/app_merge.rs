//! The app cases of `mesa merge` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn merge_help() {
    case("merge-help", &["merge", "--help"], 0);
}

#[test]
fn merge_json() {
    case("merge-json", &["merge", "b2c3d4e5", "--json"], 3);
}

#[test]
fn merge_unknown_text() {
    case("merge-unknown-text", &["merge", "b2c3d4e5"], 3);
}
