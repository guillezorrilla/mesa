//! The app cases of `mesa run` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_044_run() {
    case(
        "example-044-run",
        &[
            "run",
            "session-summary",
            "--project",
            "lantern-cove",
            "--json",
            "--",
            "focus",
            "on",
            "the",
            "tide-table",
            "tests",
        ],
        2,
    );
}

#[test]
fn run_help() {
    case("run-help", &["run", "--help"], 0);
}

#[test]
fn run_json() {
    case("run-json", &["run", "x", "--json"], 2);
}

#[test]
fn run_no_project_text() {
    case("run-no-project-text", &["run", "session-summary"], 2);
}

#[test]
fn run_secret_json() {
    case(
        "run-secret-json",
        &[
            "run",
            "mesa",
            "AKIAABCDEFGHIJKLMNOP",
            "--project",
            "lantern-cove",
            "--json",
        ],
        7,
    );
}

#[test]
fn run_session_none_json() {
    case(
        "run-session-none-json",
        &["run", "session-summary", "--session", "abcd1234", "--json"],
        3,
    );
}

#[test]
fn run_timeout_zero_json() {
    case(
        "run-timeout-zero-json",
        &[
            "run",
            "mesa",
            "--project",
            "lantern-cove",
            "--timeout",
            "0",
            "--json",
        ],
        2,
    );
}

#[test]
fn run_unknown_session_json() {
    case(
        "run-unknown-session-json",
        &["run", "mesa", "--session", "zzzz9999", "--json"],
        3,
    );
}

#[test]
fn run_unknown_skill_json() {
    case(
        "run-unknown-skill-json",
        &["run", "zzz", "--project", "lantern-cove", "--json"],
        2,
    );
}
