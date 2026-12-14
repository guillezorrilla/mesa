//! The app cases of `mesa open` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_003_open() {
    case(
        "example-003-open",
        &["open", "my-app", "--goal", "Fix the flaky login test"],
        7,
    );
}

#[test]
fn example_004_open() {
    case(
        "example-004-open",
        &["open", "my-app", "--from", "ENG-123", "--as", "goal"],
        3,
    );
}

#[test]
fn example_005_open() {
    case(
        "example-005-open",
        &["open", "my-api", "--with", "my-web", "--worktree"],
        3,
    );
}

#[test]
fn example_023_open() {
    case(
        "example-023-open",
        &[
            "open",
            "lantern-cove",
            "--goal",
            "Fix the flaky tide-table test, then open a PR",
            "--branch",
            "fix/tide-flake",
        ],
        7,
    );
}

#[test]
fn example_042_open() {
    case(
        "example-042-open",
        &[
            "open",
            "lantern-cove",
            "--after",
            "b2c3d4e5",
            "--goal",
            "Review the PR b2c3d4e5 opened",
            "--branch",
            "review/tide-flake",
        ],
        3,
    );
}

#[test]
fn open_after_none_json() {
    case(
        "open-after-none-json",
        &["open", "lantern-cove", "--after", "zzzz9999", "--json"],
        3,
    );
}

#[test]
fn open_attach_json() {
    case(
        "open-attach-json",
        &["open", "lantern-cove", "--attach", "--json"],
        2,
    );
}

#[test]
fn open_attach_text() {
    case(
        "open-attach-text",
        &["open", "lantern-cove", "--attach", "--goal", "x"],
        2,
    );
}

#[test]
fn open_background_codex_json() {
    case(
        "open-background-codex-json",
        &[
            "open",
            "lantern-cove",
            "--background",
            "--agent",
            "codex",
            "--json",
        ],
        7,
    );
}

#[test]
fn open_both_json() {
    case(
        "open-both-json",
        &[
            "open",
            "lantern-cove",
            "--worktree",
            "a",
            "--branch",
            "b",
            "--json",
        ],
        2,
    );
}

#[test]
fn open_checkout_missing_json() {
    case(
        "open-checkout-missing-json",
        &[
            "open",
            "lantern-cove",
            "--checkout",
            "nowhere",
            "--goal",
            "x",
            "--json",
        ],
        3,
    );
}

#[test]
fn open_checkout_not_worktree_json() {
    case(
        "open-checkout-not-worktree-json",
        &["open", "lantern-cove", "--checkout", ".", "--json"],
        2,
    );
}

#[test]
fn open_empty_goal_text() {
    case(
        "open-empty-goal-text",
        &["open", "lantern-cove", "--goal", " "],
        2,
    );
}

#[test]
fn open_from_worktree_json() {
    case(
        "open-from-worktree-json",
        &[
            "open",
            "my-app",
            "--from",
            "ENG-123",
            "--worktree",
            "--json",
        ],
        3,
    );
}

#[test]
fn open_help() {
    case("open-help", &["open", "--help"], 0);
}

#[test]
fn open_json() {
    case("open-json", &["open", "--json"], 2);
}

#[test]
fn open_parent_none_json() {
    case(
        "open-parent-none-json",
        &["open", "lantern-cove", "--parent", "abcd1234", "--json"],
        3,
    );
}

#[test]
fn open_terminal_goal_json() {
    case(
        "open-terminal-goal-json",
        &[
            "open",
            "lantern-cove",
            "--terminal",
            "--goal",
            "g",
            "--json",
        ],
        2,
    );
}

#[test]
fn open_unknown_text() {
    case("open-unknown-text", &["open", "nowhere"], 3);
}

#[test]
fn open_with_self_json() {
    case(
        "open-with-self-json",
        &["open", "lantern-cove", "--with", "lantern-cove", "--json"],
        7,
    );
}
