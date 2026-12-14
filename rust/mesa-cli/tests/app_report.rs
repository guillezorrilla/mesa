//! The app cases of `mesa report` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn report_help() {
    case("report-help", &["report", "--help"], 0);
}

#[test]
fn report_json() {
    case("report-json", &["report", "x", "hello", "--json"], 2);
}

#[test]
fn report_text() {
    case("report-text", &["report", "finished", "hello"], 2);
}
