//! The app cases of `mesa help` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn help_agent() {
    case("help-agent", &["help", "--agent"], 0);
}

#[test]
fn help_help() {
    case("help-help", &["help", "--help"], 0);
}

#[test]
fn help_json() {
    case("help-json", &["help", "--json"], 0);
}

#[test]
fn help() {
    case("help", &["help"], 0);
}
