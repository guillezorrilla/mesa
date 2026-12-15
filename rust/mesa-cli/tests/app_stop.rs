//! The app cases of `mesa stop` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn stop_descendants_alone_text() {
    case(
        "stop-descendants-alone-text",
        &["stop", "b2c3d4e5", "--descendants"],
        2,
    );
}

#[test]
fn stop_descendants_unknown_json() {
    case(
        "stop-descendants-unknown-json",
        &[
            "stop",
            "b2c3d4e5",
            "--descendants",
            "--expect",
            "b2c3d4e5",
            "--json",
        ],
        3,
    );
}

#[test]
fn stop_help() {
    case("stop-help", &["stop", "--help"], 0);
}

#[test]
fn stop_json() {
    case("stop-json", &["stop", "b2c3d4e5", "--json"], 3);
}

#[test]
fn stop_unknown_text() {
    case("stop-unknown-text", &["stop", "b2c3d4e5"], 3);
}
