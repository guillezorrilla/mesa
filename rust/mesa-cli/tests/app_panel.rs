//! The app cases of `mesa panel` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn panel_help() {
    case("panel-help", &["panel", "--help"], 0);
}

#[test]
fn panel_json() {
    case("panel-json", &["panel", "b2c3d4e5", "x", "--json"], 3);
}
