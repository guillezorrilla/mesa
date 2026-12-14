//! The app cases of `mesa rm` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn rm_descendants_no_expect_json() {
    case(
        "rm-descendants-no-expect-json",
        &["rm", "b2c3d4e5", "--descendants", "--json"],
        2,
    );
}

#[test]
fn rm_descendants_unknown_json() {
    case(
        "rm-descendants-unknown-json",
        &[
            "rm",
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
fn rm_expect_alone_json() {
    case(
        "rm-expect-alone-json",
        &["rm", "b2c3d4e5", "--expect", "a1", "--json"],
        2,
    );
}

#[test]
fn rm_help() {
    case("rm-help", &["rm", "--help"], 0);
}

#[test]
fn rm_json() {
    case("rm-json", &["rm", "b2c3d4e5", "--json"], 3);
}
