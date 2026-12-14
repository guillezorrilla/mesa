//! The app cases of `mesa prompt` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn prompt_help() {
    case("prompt-help", &["prompt", "--help"], 0);
}

#[test]
fn prompt_json() {
    case("prompt-json", &["prompt", "b2c3d4e5", "--json"], 3);
}
