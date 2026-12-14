//! The app cases of `mesa sleep` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn sleep_json() {
    case("sleep-json", &["sleep", "--json"], 0);
}

#[test]
fn sleep_shown_text() {
    case("sleep-shown-text", &["sleep", "--shown", "b2c3d4e5"], 0);
}
