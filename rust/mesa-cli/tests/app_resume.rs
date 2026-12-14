//! The app cases of `mesa resume` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn resume_help() {
    case("resume-help", &["resume", "--help"], 0);
}

#[test]
fn resume_interrupted_json() {
    case(
        "resume-interrupted-json",
        &["resume", "--interrupted", "--json"],
        2,
    );
}

#[test]
fn resume_json() {
    case("resume-json", &["resume", "--json"], 2);
}
