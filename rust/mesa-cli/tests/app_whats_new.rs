//! The app cases of `mesa whats-new` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn whats_new_help() {
    case("whats-new-help", &["whats-new", "--help"], 0);
}

#[test]
fn whats_new_json() {
    case("whats-new-json", &["whats-new", "--json"], 0);
}

#[test]
fn whats_new_text() {
    case("whats-new-text", &["whats-new"], 0);
}

#[test]
fn whats_new_unknown_json() {
    case(
        "whats-new-unknown-json",
        &["whats-new", "0.0.1", "--json"],
        3,
    );
}

#[test]
fn whats_new_version_json() {
    case(
        "whats-new-version-json",
        &["whats-new", "0.1.4", "--json"],
        0,
    );
}

#[test]
fn whats_new_version_text() {
    case("whats-new-version-text", &["whats-new", "0.1.4"], 0);
}
