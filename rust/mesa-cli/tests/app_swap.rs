//! The app cases of `mesa swap` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn swap_foreign_json() {
    case(
        "swap-foreign-json",
        &["swap", "ext-abc", "codex", "--json"],
        3,
    );
}

#[test]
fn swap_help() {
    case("swap-help", &["swap", "--help"], 0);
}

#[test]
fn swap_json() {
    case("swap-json", &["swap", "b2c3d4e5", "claude", "--json"], 3);
}
