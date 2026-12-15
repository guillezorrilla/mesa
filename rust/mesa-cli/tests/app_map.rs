//! The app cases of `mesa map` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn map_all_json() {
    case("map-all-json", &["map", "--all", "--json"], 0);
}

#[test]
fn map_help() {
    case("map-help", &["map", "--help"], 0);
}

#[test]
fn map_json() {
    case("map-json", &["map", "--json"], 0);
}

#[test]
fn map_text() {
    case("map-text", &["map"], 0);
}
