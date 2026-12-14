//! The app cases of `mesa type` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn type_blank_json() {
    case("type-blank-json", &["type", "x", "   ", "--json"], 2);
}

#[test]
fn type_empty_json() {
    case("type-empty-json", &["type", "zzzz9999", "  ", "--json"], 2);
}

#[test]
fn type_help() {
    case("type-help", &["type", "--help"], 0);
}

#[test]
fn type_json() {
    case("type-json", &["type", "b2c3d4e5", "x", "--json"], 3);
}

#[test]
fn type_unknown_text() {
    case("type-unknown-text", &["type", "zzzz9999", "ls"], 3);
}
