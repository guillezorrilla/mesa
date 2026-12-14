//! The app cases of `mesa interrupt` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn interrupt_help() {
    case("interrupt-help", &["interrupt", "--help"], 0);
}

#[test]
fn interrupt_json() {
    case("interrupt-json", &["interrupt", "b2c3d4e5", "--json"], 3);
}

#[test]
fn interrupt_text() {
    case("interrupt-text", &["interrupt", "b2c3d4e5"], 3);
}
