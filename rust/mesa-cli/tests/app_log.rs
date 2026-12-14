//! The app cases of `mesa log` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn log_blank_json() {
    case("log-blank-json", &["log", " \n ", "--json"], 2);
}

#[test]
fn log_help() {
    case("log-help", &["log", "--help"], 0);
}

#[test]
fn log_json() {
    case("log-json", &["log", "hello", "--json"], 0);
}

#[test]
fn log_lines_json() {
    case("log-lines-json", &["log", "first\n  second", "--json"], 0);
}

#[test]
fn log_text() {
    case("log-text", &["log", "merged the parser"], 0);
}
