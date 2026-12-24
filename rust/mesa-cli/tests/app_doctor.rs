//! The app cases of `mesa doctor` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};

#[test]
fn doctor_fix_json() {
    case("doctor-fix-json", &["doctor", "--fix", "--json"], 3);
}

#[test]
fn doctor_help() {
    case("doctor-help", &["doctor", "--help"], 0);
}

#[test]
fn doctor_install_unknown_json() {
    case(
        "doctor-install-unknown-json",
        &["doctor", "install", "nope", "--json"],
        2,
    );
}

#[test]
fn doctor_json() {
    case("doctor-json", &["doctor", "--json"], 3);
}

/// Only an agent that is on this computer is to have hooks.
#[test]
fn only_an_agent_that_is_there_needs_hooks() {
    let live = Live::new();
    // One that does not answer is there all the same.
    live.tool("codex", "echo broken >&2; exit 1");
    let (_, out, _) = live.run(&["doctor", "--json"], "", &[]);
    let said: serde_json::Value = serde_json::from_str(&out).unwrap();
    let found = said.to_string();
    assert!(found.contains("claude is not installed"), "{found}");
    assert!(!found.contains("codex is not installed"), "{found}");
    assert!(found.contains("mesa hooks install"), "{found}");
}

#[test]
fn doctor_other_profile_json() {
    case(
        "doctor-other-profile-json",
        &["doctor", "--profile", "nope", "--json"],
        3,
    );
}

#[test]
fn example_001_doctor() {
    case("example-001-doctor", &["doctor"], 3);
}
