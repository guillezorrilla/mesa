//! The app cases of `mesa dependency` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn dependency_help() {
    case("dependency-help", &["dependency", "--help"], 0);
}

#[test]
fn dependency_json() {
    case("dependency-json", &["dependency", "b2c3d4e5", "--json"], 2);
}

#[test]
fn dependency_text() {
    case("dependency-text", &["dependency", "b2c3d4e5"], 2);
}
