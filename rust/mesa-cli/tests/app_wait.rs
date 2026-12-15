//! The app cases of `mesa wait` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn wait_unknown_json() {
    case("wait-unknown-json", &["wait", "nope", "--json"], 3);
}

#[test]
fn wait_zero_json() {
    case(
        "wait-zero-json",
        &["wait", "b2c3d4e5", "--timeout", "0", "--json"],
        3,
    );
}
