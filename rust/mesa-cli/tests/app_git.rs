//! The app cases of `mesa git` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn git_branch_checkout_help() {
    case(
        "git-branch-checkout-help",
        &["git", "branch", "checkout", "--help"],
        0,
    );
}

#[test]
fn git_branch_checkout_json() {
    case(
        "git-branch-checkout-json",
        &["git", "branch", "checkout", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn git_branch_checkout_main_json() {
    case(
        "git-branch-checkout-main-json",
        &[
            "git",
            "branch",
            "checkout",
            "lantern-cove",
            "main",
            "--json",
        ],
        0,
    );
}

#[test]
fn git_branch_create_bad_base_json() {
    case(
        "git-branch-create-bad-base-json",
        &[
            "git",
            "branch",
            "create",
            "lantern-cove",
            "x",
            "--base",
            "nope",
            "--json",
        ],
        2,
    );
}

#[test]
fn git_branch_create_bad_name_json() {
    case(
        "git-branch-create-bad-name-json",
        &[
            "git",
            "branch",
            "create",
            "lantern-cove",
            "bad..name",
            "--json",
        ],
        2,
    );
}

#[test]
fn git_branch_create_help() {
    case(
        "git-branch-create-help",
        &["git", "branch", "create", "--help"],
        0,
    );
}

#[test]
fn git_branch_create_json() {
    case(
        "git-branch-create-json",
        &["git", "branch", "create", "lantern-cove", "x", "--json"],
        0,
    );
}

#[test]
fn git_branch_create_text() {
    case(
        "git-branch-create-text",
        &["git", "branch", "create", "lantern-cove", "feature/readme"],
        0,
    );
}

#[test]
fn git_branch_delete_help() {
    case(
        "git-branch-delete-help",
        &["git", "branch", "delete", "--help"],
        0,
    );
}

#[test]
fn git_branch_delete_json() {
    case(
        "git-branch-delete-json",
        &["git", "branch", "delete", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn git_branch_delete_text() {
    case(
        "git-branch-delete-text",
        &["git", "branch", "delete", "lantern-cove", "x"],
        2,
    );
}

#[test]
fn git_branches_help() {
    case("git-branches-help", &["git", "branches", "--help"], 0);
}

#[test]
fn git_branches_json() {
    case(
        "git-branches-json",
        &["git", "branches", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_branches_text() {
    case("git-branches-text", &["git", "branches", "lantern-cove"], 0);
}

#[test]
fn git_commit_blank_json() {
    case(
        "git-commit-blank-json",
        &["git", "commit", "lantern-cove", "--message", "  ", "--json"],
        2,
    );
}

#[test]
fn git_commit_help() {
    case("git-commit-help", &["git", "commit", "--help"], 0);
}

#[test]
fn git_commit_json() {
    case(
        "git-commit-json",
        &["git", "commit", "lantern-cove", "--message", "x", "--json"],
        2,
    );
}

#[test]
fn git_commit_text() {
    case(
        "git-commit-text",
        &["git", "commit", "lantern-cove", "--message", "x"],
        2,
    );
}

#[test]
fn git_compare_help() {
    case("git-compare-help", &["git", "compare", "--help"], 0);
}

#[test]
fn git_compare_json() {
    case(
        "git-compare-json",
        &["git", "compare", "lantern-cove", "x", "x", "--json"],
        2,
    );
}

#[test]
fn git_compare_same_json() {
    case(
        "git-compare-same-json",
        &["git", "compare", "lantern-cove", "main", "main", "--json"],
        0,
    );
}

#[test]
fn git_diff_help() {
    case("git-diff-help", &["git", "diff", "--help"], 0);
}

#[test]
fn git_diff_json() {
    case(
        "git-diff-json",
        &["git", "diff", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_discard_both_json() {
    case(
        "git-discard-both-json",
        &[
            "git",
            "discard",
            "lantern-cove",
            "README.md",
            "--all",
            "--json",
        ],
        2,
    );
}

#[test]
fn git_discard_help() {
    case("git-discard-help", &["git", "discard", "--help"], 0);
}

#[test]
fn git_discard_json() {
    case(
        "git-discard-json",
        &["git", "discard", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_fix_help() {
    case("git-fix-help", &["git", "fix", "--help"], 0);
}

#[test]
fn git_fix_json() {
    case("git-fix-json", &["git", "fix", "lantern-cove", "--json"], 0);
}

#[test]
fn git_graph_branch_json() {
    case(
        "git-graph-branch-json",
        &["git", "graph", "lantern-cove", "--branch", "main", "--json"],
        0,
    );
}

#[test]
fn git_graph_help() {
    case("git-graph-help", &["git", "graph", "--help"], 0);
}

#[test]
fn git_graph_json() {
    case(
        "git-graph-json",
        &["git", "graph", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_insight_help() {
    case("git-insight-help", &["git", "insight", "--help"], 0);
}

#[test]
fn git_insight_json() {
    case(
        "git-insight-json",
        &["git", "insight", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_insight_unknown_json() {
    case(
        "git-insight-unknown-json",
        &["git", "insight", "nope", "--json"],
        3,
    );
}

#[test]
fn git_message_help() {
    case("git-message-help", &["git", "message", "--help"], 0);
}

#[test]
fn git_message_json() {
    case(
        "git-message-json",
        &["git", "message", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_message_nothing_json() {
    case(
        "git-message-nothing-json",
        &["git", "message", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_message_nothing_text() {
    case(
        "git-message-nothing-text",
        &["git", "message", "lantern-cove"],
        2,
    );
}

#[test]
fn git_pr_text_help() {
    case("git-pr-text-help", &["git", "pr-text", "--help"], 0);
}

#[test]
fn git_pr_text_json() {
    case(
        "git-pr-text-json",
        &["git", "pr-text", "lantern-cove", "--json"],
        7,
    );
}

#[test]
fn git_pull_help() {
    case("git-pull-help", &["git", "pull", "--help"], 0);
}

#[test]
fn git_pull_json() {
    case(
        "git-pull-json",
        &["git", "pull", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_pull_text() {
    case("git-pull-text", &["git", "pull", "lantern-cove"], 2);
}

#[test]
fn git_push_checkout_missing_json() {
    case(
        "git-push-checkout-missing-json",
        &[
            "git",
            "push",
            "lantern-cove",
            "--checkout",
            "/nowhere",
            "--json",
        ],
        3,
    );
}

#[test]
fn git_push_help() {
    case("git-push-help", &["git", "push", "--help"], 0);
}

#[test]
fn git_push_json() {
    case(
        "git-push-json",
        &["git", "push", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_push_text() {
    case("git-push-text", &["git", "push", "lantern-cove"], 2);
}

#[test]
fn git_resolve_help() {
    case("git-resolve-help", &["git", "resolve", "--help"], 0);
}

#[test]
fn git_resolve_json() {
    case(
        "git-resolve-json",
        &["git", "resolve", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_resolve_none_json() {
    case(
        "git-resolve-none-json",
        &["git", "resolve", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_stage_bad_path_json() {
    case(
        "git-stage-bad-path-json",
        &["git", "stage", "lantern-cove", "../x", "--json"],
        2,
    );
}

#[test]
fn git_stage_expect_json() {
    case(
        "git-stage-expect-json",
        &[
            "git",
            "stage",
            "lantern-cove",
            "README.md",
            "--expect=-1,1 +1,1",
            "--json",
        ],
        2,
    );
}

#[test]
fn git_stage_help() {
    case("git-stage-help", &["git", "stage", "--help"], 0);
}

#[test]
fn git_stage_json() {
    case(
        "git-stage-json",
        &["git", "stage", "lantern-cove", "README.md", "--json"],
        0,
    );
}

#[test]
fn git_stage_text() {
    case(
        "git-stage-text",
        &["git", "stage", "lantern-cove", "README.md"],
        0,
    );
}

#[test]
fn git_stash_apply_help() {
    case(
        "git-stash-apply-help",
        &["git", "stash", "apply", "--help"],
        0,
    );
}

#[test]
fn git_stash_apply_json() {
    case(
        "git-stash-apply-json",
        &["git", "stash", "apply", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn git_stash_create_help() {
    case(
        "git-stash-create-help",
        &["git", "stash", "create", "--help"],
        0,
    );
}

#[test]
fn git_stash_create_json() {
    case(
        "git-stash-create-json",
        &["git", "stash", "create", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_stash_create_text() {
    case(
        "git-stash-create-text",
        &["git", "stash", "create", "lantern-cove", "--message", "wip"],
        0,
    );
}

#[test]
fn git_stash_drop_help() {
    case(
        "git-stash-drop-help",
        &["git", "stash", "drop", "--help"],
        0,
    );
}

#[test]
fn git_stash_drop_json() {
    case(
        "git-stash-drop-json",
        &["git", "stash", "drop", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn git_stash_pop_help() {
    case("git-stash-pop-help", &["git", "stash", "pop", "--help"], 0);
}

#[test]
fn git_stash_pop_json() {
    case(
        "git-stash-pop-json",
        &["git", "stash", "pop", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn git_stash_pop_text() {
    case(
        "git-stash-pop-text",
        &["git", "stash", "pop", "lantern-cove", "stash@{x}"],
        2,
    );
}

#[test]
fn git_stashes_help() {
    case("git-stashes-help", &["git", "stashes", "--help"], 0);
}

#[test]
fn git_stashes_json() {
    case(
        "git-stashes-json",
        &["git", "stashes", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_stashes_text() {
    case("git-stashes-text", &["git", "stashes", "lantern-cove"], 0);
}

#[test]
fn git_status_help() {
    case("git-status-help", &["git", "status", "--help"], 0);
}

#[test]
fn git_status_json() {
    case(
        "git-status-json",
        &["git", "status", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn git_status_no_profile_text() {
    case(
        "git-status-no-profile-text",
        &["--profile", "work", "git", "status", "lantern-cove"],
        3,
    );
}

#[test]
fn git_status_text() {
    case("git-status-text", &["git", "status", "lantern-cove"], 0);
}

#[test]
fn git_status_unknown_json() {
    case(
        "git-status-unknown-json",
        &["git", "status", "nope", "--json"],
        3,
    );
}

#[test]
fn git_tracking_help() {
    case("git-tracking-help", &["git", "tracking", "--help"], 0);
}

#[test]
fn git_tracking_json() {
    case(
        "git-tracking-json",
        &["git", "tracking", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn git_unstage_help() {
    case("git-unstage-help", &["git", "unstage", "--help"], 0);
}

#[test]
fn git_unstage_json() {
    case(
        "git-unstage-json",
        &["git", "unstage", "lantern-cove", "README.md", "--json"],
        0,
    );
}

#[test]
fn git_unstage_text() {
    case(
        "git-unstage-text",
        &["git", "unstage", "lantern-cove", "README.md"],
        0,
    );
}
