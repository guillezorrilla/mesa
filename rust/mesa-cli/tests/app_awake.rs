//! The app cases of `mesa awake` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn awake_bad_mode_json() {
    case("awake-bad-mode-json", &["awake", "always", "--json"], 2);
}

#[test]
fn awake_bad_mode() {
    case("awake-bad-mode", &["awake", "sometimes"], 2);
}

#[test]
fn awake_json() {
    case("awake-json", &["awake", "--json"], 0);
}

#[test]
fn awake_text() {
    case("awake-text", &["awake"], 0);
}
