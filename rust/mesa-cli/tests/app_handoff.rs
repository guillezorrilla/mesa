//! The app cases of `mesa handoff` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_043_handoff() {
    case(
        "example-043-handoff",
        &[
            "handoff",
            "$MESA_SESSION_ID",
            "--note",
            "/tmp/handoff-$MESA_SESSION_ID.md",
        ],
        3,
    );
}

#[test]
fn handoff_help() {
    case("handoff-help", &["handoff", "--help"], 0);
}

#[test]
fn handoff_json() {
    case(
        "handoff-json",
        &["handoff", "b2c3d4e5", "--note", "x", "--json"],
        3,
    );
}
