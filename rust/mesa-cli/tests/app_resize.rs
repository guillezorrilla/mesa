//! The app cases of `mesa resize` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn resize_big_text() {
    case(
        "resize-big-text",
        &["resize", "b2c3d4e5", "9007199254740992", "40"],
        2,
    );
}

#[test]
fn resize_help() {
    case("resize-help", &["resize", "--help"], 0);
}

#[test]
fn resize_json() {
    case(
        "resize-json",
        &["resize", "b2c3d4e5", "x", "x", "--json"],
        2,
    );
}
