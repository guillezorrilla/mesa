//! The app cases of `mesa ports` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn ports_help() {
    case("ports-help", &["ports", "--help"], 0);
}

#[test]
fn ports_json() {
    case("ports-json", &["ports", "--json"], 0);
}

#[test]
fn ports_text() {
    case("ports-text", &["ports"], 0);
}
