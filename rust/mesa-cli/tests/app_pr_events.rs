//! The app cases of `mesa pr-events` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn pr_events_deliver_off_json() {
    case(
        "pr-events-deliver-off-json",
        &["pr-events", "--deliver", "--json"],
        2,
    );
}

#[test]
fn pr_events_help() {
    case("pr-events-help", &["pr-events", "--help"], 0);
}

#[test]
fn pr_events_json() {
    case("pr-events-json", &["pr-events", "--json"], 0);
}

#[test]
fn pr_events_text() {
    case("pr-events-text", &["pr-events"], 0);
}
