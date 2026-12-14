//! The app cases of `mesa discover` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn discover_adopt_file_text() {
    case(
        "discover-adopt-file-text",
        &["discover", "adopt", "/etc/hosts"],
        3,
    );
}

#[test]
fn discover_adopt_help() {
    case("discover-adopt-help", &["discover", "adopt", "--help"], 0);
}

#[test]
fn discover_adopt_json() {
    case(
        "discover-adopt-json",
        &["discover", "adopt", "README.md", "--json"],
        3,
    );
}

#[test]
fn discover_days_json() {
    case(
        "discover-days-json",
        &["discover", "--days", "7", "--json"],
        0,
    );
}

#[test]
fn discover_days_range_json() {
    case(
        "discover-days-range-json",
        &["discover", "--days", "0", "--json"],
        2,
    );
}

#[test]
fn discover_days_word_json() {
    case(
        "discover-days-word-json",
        &["discover", "--days", "week", "--json"],
        2,
    );
}

#[test]
fn discover_help() {
    case("discover-help", &["discover", "--help"], 0);
}

#[test]
fn discover_json() {
    case("discover-json", &["discover", "--json"], 0);
}

#[test]
fn example_002_discover() {
    case("example-002-discover", &["discover"], 0);
}
