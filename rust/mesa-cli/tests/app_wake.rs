//! The app cases of `mesa wake` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn wake_help() {
    case("wake-help", &["wake", "--help"], 0);
}

#[test]
fn wake_json() {
    case("wake-json", &["wake", "b2c3d4e5", "--json"], 3);
}

#[test]
fn wake_unknown_text() {
    case("wake-unknown-text", &["wake", "b2c3d4e5"], 3);
}
