//! The app cases of `mesa answer` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn answer_help() {
    case("answer-help", &["answer", "--help"], 0);
}

#[test]
fn answer_json() {
    case("answer-json", &["answer", "b2c3d4e5", "--json"], 3);
}

#[test]
fn answer_unknown_json() {
    case(
        "answer-unknown-json",
        &["answer", "nope", "--option", "1", "--json"],
        2,
    );
}

#[test]
fn answer_unknown_text() {
    case("answer-unknown-text", &["answer", "b2c3d4e5", "1"], 3);
}

#[test]
fn answer_via_bogus_json() {
    case(
        "answer-via-bogus-json",
        &["answer", "b2c3d4e5", "1", "--via", "fax", "--json"],
        2,
    );
}
