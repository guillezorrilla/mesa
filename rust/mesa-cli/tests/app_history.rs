//! The app cases of `mesa history` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn history_help() {
    case("history-help", &["history", "--help"], 0);
}

#[test]
fn history_json() {
    case("history-json", &["history", "lantern-cove", "--json"], 0);
}

#[test]
fn history_search_a_json() {
    case(
        "history-search-a-json",
        &["history", "search", "lantern-cove", "a", "--json"],
        2,
    );
}

#[test]
fn history_search_empty_json() {
    case(
        "history-search-empty-json",
        &["history", "search", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn history_search_help() {
    case("history-search-help", &["history", "search", "--help"], 0);
}

#[test]
fn history_search_json() {
    case(
        "history-search-json",
        &["history", "search", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn history_search_no_profile_text() {
    case(
        "history-search-no-profile-text",
        &["--profile", "work", "history", "search", "lantern-cove"],
        3,
    );
}

#[test]
fn history_search_tide_json() {
    case(
        "history-search-tide-json",
        &["history", "search", "lantern-cove", "tide", "--json"],
        0,
    );
}

#[test]
fn history_text() {
    case("history-text", &["history", "lantern-cove"], 0);
}

#[test]
fn history_unknown_json() {
    case("history-unknown-json", &["history", "nope", "--json"], 3);
}
