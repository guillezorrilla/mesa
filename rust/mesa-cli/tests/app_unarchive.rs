//! The app cases of `mesa unarchive` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn unarchive_help() {
    case("unarchive-help", &["unarchive", "--help"], 0);
}

#[test]
fn unarchive_json() {
    case("unarchive-json", &["unarchive", "b2c3d4e5", "--json"], 3);
}

#[test]
fn unarchive_resume_json() {
    case(
        "unarchive-resume-json",
        &["unarchive", "b2c3d4e5", "--resume", "--json"],
        3,
    );
}
