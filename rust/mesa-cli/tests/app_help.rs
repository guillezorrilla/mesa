//! The app cases of `mesa help` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn help_agent() {
    case("help-agent", &["help", "--agent"], 0);
}

// #1446: the index, one command's section, a family's, and the whole reference.
#[test]
fn help_agent_all() {
    case("help-agent-all", &["help", "--agent", "--all"], 0);
}

#[test]
fn help_agent_worker() {
    case("help-agent-worker", &["help", "--agent", "worker"], 0);
}

#[test]
fn help_agent_unknown_json() {
    case(
        "help-agent-unknown-json",
        &["help", "--agent", "nowhere", "--json"],
        3,
    );
}

#[test]
fn help_agent_index_is_short_and_ends_naming_one_command() {
    let live = common::Live::new();
    let (code, out, _) = live.run(&["help", "--agent"], "", &[]);
    assert_eq!(code, Some(0));
    assert!(out.len() < 8000, "{} characters", out.len());
    assert!(
        out.trim_end()
            .lines()
            .last()
            .unwrap()
            .contains("mesa help --agent <command>")
    );
    let (_, tasks, _) = live.run(&["help", "--agent", "tasks"], "", &[]);
    assert!(tasks.starts_with("## tasks\n") && tasks.contains("### `mesa tasks create"));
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
