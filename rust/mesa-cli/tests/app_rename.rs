//! The app cases of `mesa rename` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn rename_help() {
    case("rename-help", &["rename", "--help"], 0);
}

#[test]
fn rename_json() {
    case("rename-json", &["rename", "b2c3d4e5", "--json"], 2);
}
