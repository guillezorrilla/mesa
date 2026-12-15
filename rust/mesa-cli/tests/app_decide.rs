//! The app cases of `mesa decide` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn decide_bad_question_json() {
    case("decide-bad-question-json", &["decide", "--json"], 2);
}

#[test]
fn decide_blank_text() {
    case("decide-blank-text", &["decide"], 2);
}

#[test]
fn decide_help() {
    case("decide-help", &["decide", "--help"], 0);
}

#[test]
fn decide_json() {
    case("decide-json", &["decide", "--json"], 2);
}

#[test]
fn decide_rules_json() {
    case("decide-rules-json", &["decide", "--json"], 0);
}

#[test]
fn decide_rules_text() {
    case("decide-rules-text", &["decide"], 0);
}
