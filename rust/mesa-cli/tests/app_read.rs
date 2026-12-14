//! The app cases of `mesa read` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn read_help() {
    case("read-help", &["read", "--help"], 0);
}

#[test]
fn read_json() {
    case("read-json", &["read", "b2c3d4e5", "--json"], 3);
}

#[test]
fn read_many_json() {
    case(
        "read-many-json",
        &["read", "b2c3d4e5", "ext-1", "b2c3d4e5", "--json"],
        3,
    );
}
