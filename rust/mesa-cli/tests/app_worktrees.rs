//! The app cases of `mesa worktrees` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn worktrees_apply_help() {
    case("worktrees-apply-help", &["worktrees", "apply", "--help"], 0);
}

#[test]
fn worktrees_apply_json() {
    case(
        "worktrees-apply-json",
        &[
            "worktrees",
            "apply",
            "lantern-cove",
            "--action",
            "x",
            "--token",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn worktrees_create_bad_branch_json() {
    case(
        "worktrees-create-bad-branch-json",
        &["worktrees", "create", "lantern-cove", "a..b", "--json"],
        2,
    );
}

#[test]
fn worktrees_create_base_json() {
    case(
        "worktrees-create-base-json",
        &[
            "worktrees",
            "create",
            "lantern-cove",
            "feat/one",
            "--base",
            "main",
            "--json",
        ],
        0,
    );
}

#[test]
fn worktrees_create_help() {
    case(
        "worktrees-create-help",
        &["worktrees", "create", "--help"],
        0,
    );
}

#[test]
fn worktrees_create_json() {
    case(
        "worktrees-create-json",
        &["worktrees", "create", "lantern-cove", "x", "--json"],
        0,
    );
}

#[test]
fn worktrees_create_unknown_json() {
    case(
        "worktrees-create-unknown-json",
        &["worktrees", "create", "nope", "x", "--json"],
        3,
    );
}

#[test]
fn worktrees_list_bad_state_json() {
    case(
        "worktrees-list-bad-state-json",
        &[
            "worktrees",
            "list",
            "lantern-cove",
            "--state",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn worktrees_list_branch_json() {
    case(
        "worktrees-list-branch-json",
        &[
            "worktrees",
            "list",
            "lantern-cove",
            "--branch",
            "nope",
            "--json",
        ],
        0,
    );
}

#[test]
fn worktrees_list_help() {
    case("worktrees-list-help", &["worktrees", "list", "--help"], 0);
}

#[test]
fn worktrees_list_json() {
    case(
        "worktrees-list-json",
        &["worktrees", "list", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn worktrees_list_ready_json() {
    case(
        "worktrees-list-ready-json",
        &[
            "worktrees",
            "list",
            "lantern-cove",
            "--state",
            "ready",
            "--json",
        ],
        0,
    );
}

#[test]
fn worktrees_list_refresh_json() {
    case(
        "worktrees-list-refresh-json",
        &["worktrees", "list", "lantern-cove", "--refresh", "--json"],
        2,
    );
}

#[test]
fn worktrees_list_text() {
    case(
        "worktrees-list-text",
        &["worktrees", "list", "lantern-cove"],
        0,
    );
}

#[test]
fn worktrees_preview_help() {
    case(
        "worktrees-preview-help",
        &["worktrees", "preview", "--help"],
        0,
    );
}

#[test]
fn worktrees_preview_json() {
    case(
        "worktrees-preview-json",
        &[
            "worktrees",
            "preview",
            "lantern-cove",
            "--action",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn worktrees_rerun_help() {
    case("worktrees-rerun-help", &["worktrees", "rerun", "--help"], 0);
}

#[test]
fn worktrees_rerun_json() {
    case(
        "worktrees-rerun-json",
        &["worktrees", "rerun", "lantern-cove", "x", "--json"],
        3,
    );
}

#[test]
fn worktrees_rerun_missing_text() {
    case(
        "worktrees-rerun-missing-text",
        &["worktrees", "rerun", "lantern-cove", "/nowhere/x"],
        3,
    );
}

#[test]
fn worktrees_rerun_unknown_json() {
    case(
        "worktrees-rerun-unknown-json",
        &["worktrees", "rerun", "nowhere", "x", "--json"],
        3,
    );
}
