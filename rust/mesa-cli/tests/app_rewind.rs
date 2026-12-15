//! The app cases of `mesa rewind` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn rewind_help() {
    case("rewind-help", &["rewind", "--help"], 0);
}

#[test]
fn rewind_json() {
    case("rewind-json", &["rewind", "--json"], 0);
}

#[test]
fn rewind_text() {
    case("rewind-text", &["rewind"], 0);
}
