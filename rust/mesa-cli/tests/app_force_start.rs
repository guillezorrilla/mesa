//! The app cases of `mesa force-start` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn force_start_help() {
    case("force-start-help", &["force-start", "--help"], 0);
}

#[test]
fn force_start_json() {
    case(
        "force-start-json",
        &["force-start", "b2c3d4e5", "--json"],
        3,
    );
}
