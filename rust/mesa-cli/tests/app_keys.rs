//! The app cases of `mesa keys` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn keys_bad_json() {
    case(
        "keys-bad-json",
        &["keys", "b2c3d4e5", "Esc", "C-c", "--json"],
        2,
    );
}

#[test]
fn keys_help() {
    case("keys-help", &["keys", "--help"], 0);
}

#[test]
fn keys_json() {
    case("keys-json", &["keys", "b2c3d4e5", "--json"], 2);
}

#[test]
fn keys_none_text() {
    case("keys-none-text", &["keys", "b2c3d4e5"], 2);
}
