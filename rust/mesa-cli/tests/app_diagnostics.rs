//! The app cases of `mesa diagnostics` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn diagnostics_help() {
    case("diagnostics-help", &["diagnostics", "--help"], 0);
}

#[test]
fn diagnostics_json() {
    case("diagnostics-json", &["diagnostics", "--json"], 0);
}

#[test]
fn diagnostics_text() {
    case("diagnostics-text", &["diagnostics"], 0);
}
