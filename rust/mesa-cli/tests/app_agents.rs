//! The app cases of `mesa agents` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn agents_help() {
    case("agents-help", &["agents", "--help"], 0);
}

#[test]
fn agents_json() {
    case("agents-json", &["agents", "--json"], 0);
}
