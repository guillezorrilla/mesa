//! The app cases of `mesa commands` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn commands_bad_agent_json() {
    case(
        "commands-bad-agent-json",
        &["commands", "--agent", "gpt", "--json"],
        2,
    );
}

#[test]
fn commands_help() {
    case("commands-help", &["commands", "--help"], 0);
}

#[test]
fn commands_json() {
    case("commands-json", &["commands", "x", "--json"], 3);
}
