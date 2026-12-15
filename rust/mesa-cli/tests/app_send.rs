//! The app cases of `mesa send` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_025_send() {
    case(
        "example-025-send",
        &["send", "b2c3d4e5", "Which test did you change?"],
        3,
    );
}

#[test]
fn example_026_send() {
    case(
        "example-026-send",
        &[
            "send",
            "a1b2c3d4",
            "The tide-table test; it needed a fixed clock",
        ],
        3,
    );
}

#[test]
fn example_027_send() {
    case(
        "example-027-send",
        &[
            "send",
            "b2c3d4e5",
            "Rebase onto main and rerun the tide tests",
            "--yes",
        ],
        3,
    );
}

#[test]
fn send_help() {
    case("send-help", &["send", "--help"], 0);
}

#[test]
fn send_json() {
    case("send-json", &["send", "b2c3d4e5", "x", "--json"], 3);
}
