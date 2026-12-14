//! The app cases of `mesa unregister` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn unregister_help() {
    case("unregister-help", &["unregister", "--help"], 0);
}

#[test]
fn unregister_json() {
    case("unregister-json", &["unregister", "x", "--json"], 3);
}

#[test]
fn unregister_unknown_text() {
    case("unregister-unknown-text", &["unregister", "nope"], 3);
}
