//! The app cases of `mesa guardrail` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn guardrail_check_help() {
    case("guardrail-check-help", &["guardrail", "check", "--help"], 0);
}

#[test]
fn guardrail_check_json() {
    case(
        "guardrail-check-json",
        &["guardrail", "check", "hello", "--json"],
        0,
    );
}

#[test]
fn guardrail_check_project_json() {
    case(
        "guardrail-check-project-json",
        &[
            "guardrail",
            "check",
            "hello",
            "--project",
            "lantern-cove",
            "--json",
        ],
        0,
    );
}

#[test]
fn guardrail_check_text() {
    case("guardrail-check-text", &["guardrail", "check", "hello"], 0);
}

#[test]
fn guardrail_check_unknown_project_json() {
    case(
        "guardrail-check-unknown-project-json",
        &["guardrail", "check", "hello", "--project", "nope", "--json"],
        0,
    );
}
