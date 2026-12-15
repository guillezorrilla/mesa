//! The app cases of `mesa usage` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn usage_help() {
    case("usage-help", &["usage", "--help"], 0);
}

#[test]
fn usage_json() {
    case("usage-json", &["usage", "--json"], 0);
}

#[test]
fn usage_session_json() {
    case(
        "usage-session-json",
        &["usage", "--session", "ab12cd34", "--json"],
        0,
    );
}

#[test]
fn usage_limits_json() {
    case("usage-limits-json", &["usage", "limits", "--json"], 0);
}

#[test]
fn usage_text() {
    case("usage-text", &["usage"], 0);
}
