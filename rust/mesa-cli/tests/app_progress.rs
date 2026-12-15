//! The app cases of `mesa progress` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_041_progress() {
    case(
        "example-041-progress",
        &["progress", "Running the tide-table tests"],
        2,
    );
}

#[test]
fn progress_both_text() {
    case("progress-both-text", &["progress", "x", "--clear"], 2);
}

#[test]
fn progress_help() {
    case("progress-help", &["progress", "--help"], 0);
}

#[test]
fn progress_json() {
    case("progress-json", &["progress", "--json"], 2);
}
