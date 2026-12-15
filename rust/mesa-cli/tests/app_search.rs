//! The app cases of `mesa search` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn search_grid_json() {
    case("search-grid-json", &["search", "grid", "--json"], 0);
}

#[test]
fn search_help() {
    case("search-help", &["search", "--help"], 0);
}

#[test]
fn search_json() {
    case("search-json", &["search", "--json"], 0);
}

#[test]
fn search_lantern_text() {
    case("search-lantern-text", &["search", "lantern"], 0);
}

#[test]
fn search_sessions_json() {
    case(
        "search-sessions-json",
        &["search", "--sessions", "--json"],
        0,
    );
}
