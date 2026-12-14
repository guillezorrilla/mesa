//! The app cases of `mesa prs` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn prs_all_json() {
    case("prs-all-json", &["prs", "--all", "--json"], 0);
}

#[test]
fn prs_diff_help() {
    case("prs-diff-help", &["prs", "diff", "--help"], 0);
}

#[test]
fn prs_diff_json() {
    case(
        "prs-diff-json",
        &["prs", "diff", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn prs_discard_help() {
    case("prs-discard-help", &["prs", "discard", "--help"], 0);
}

#[test]
fn prs_discard_json() {
    case(
        "prs-discard-json",
        &["prs", "discard", "lantern-cove", "x", "x", "--json"],
        2,
    );
}

#[test]
fn prs_draft_help() {
    case("prs-draft-help", &["prs", "draft", "--help"], 0);
}

#[test]
fn prs_draft_json() {
    case(
        "prs-draft-json",
        &["prs", "draft", "lantern-cove", "--text", "x", "--json"],
        2,
    );
}

#[test]
fn prs_draft_unknown_text() {
    case(
        "prs-draft-unknown-text",
        &["prs", "draft", "nowhere", "1"],
        2,
    );
}

#[test]
fn prs_drafts_help() {
    case("prs-drafts-help", &["prs", "drafts", "--help"], 0);
}

#[test]
fn prs_drafts_json() {
    case(
        "prs-drafts-json",
        &["prs", "drafts", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn prs_help() {
    case("prs-help", &["prs", "--help"], 0);
}

#[test]
fn prs_json() {
    case("prs-json", &["prs", "--json"], 0);
}

#[test]
fn prs_merge_bad_number_json() {
    case(
        "prs-merge-bad-number-json",
        &["prs", "merge", "lantern-cove", "5x", "--json"],
        2,
    );
}

#[test]
fn prs_merge_caller_json() {
    case(
        "prs-merge-caller-json",
        &[
            "prs",
            "merge",
            "lantern-cove",
            "1",
            "--caller",
            "bot",
            "--json",
        ],
        2,
    );
}

#[test]
fn prs_merge_help() {
    case("prs-merge-help", &["prs", "merge", "--help"], 0);
}

#[test]
fn prs_merge_json() {
    case("prs-merge-json", &["prs", "merge", "x", "--json"], 2);
}

#[test]
fn prs_merge_methods_json() {
    case(
        "prs-merge-methods-json",
        &[
            "prs",
            "merge",
            "lantern-cove",
            "1",
            "--squash",
            "--rebase",
            "--json",
        ],
        2,
    );
}

#[test]
fn prs_merge_not_pr_url_json() {
    case(
        "prs-merge-not-pr-url-json",
        &[
            "prs",
            "merge",
            "https://example.com/acme/x/pull/5",
            "--json",
        ],
        2,
    );
}

#[test]
fn prs_merge_url_json() {
    case(
        "prs-merge-url-json",
        &["prs", "merge", "https://github.com/acme/x/pull/5", "--json"],
        3,
    );
}

#[test]
fn prs_project_json() {
    case(
        "prs-project-json",
        &["prs", "--project", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn prs_publish_help() {
    case("prs-publish-help", &["prs", "publish", "--help"], 0);
}

#[test]
fn prs_publish_json() {
    case(
        "prs-publish-json",
        &["prs", "publish", "lantern-cove", "--json"],
        2,
    );
}

#[test]
fn prs_publish_no_project_text() {
    case("prs-publish-no-project-text", &["prs", "publish", "12"], 2);
}

#[test]
fn prs_resolve_help() {
    case("prs-resolve-help", &["prs", "resolve", "--help"], 0);
}

#[test]
fn prs_resolve_json() {
    case(
        "prs-resolve-json",
        &["prs", "resolve", "lantern-cove", "x", "x", "--json"],
        2,
    );
}

#[test]
fn prs_setup_help() {
    case("prs-setup-help", &["prs", "setup", "--help"], 0);
}

#[test]
fn prs_setup_json() {
    case("prs-setup-json", &["prs", "setup", "--json"], 0);
}

#[test]
fn prs_setup_project_json() {
    case(
        "prs-setup-project-json",
        &["prs", "setup", "--project", "my-app", "--json"],
        0,
    );
}

#[test]
fn prs_setup_text() {
    case("prs-setup-text", &["prs", "setup"], 0);
}

#[test]
fn prs_setup_unknown_json() {
    case(
        "prs-setup-unknown-json",
        &["prs", "setup", "--project", "nope", "--json"],
        3,
    );
}

#[test]
fn prs_show_help() {
    case("prs-show-help", &["prs", "show", "--help"], 0);
}

#[test]
fn prs_show_json() {
    case(
        "prs-show-json",
        &["prs", "show", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn prs_show_number_text() {
    case(
        "prs-show-number-text",
        &["prs", "show", "lantern-cove", "x"],
        2,
    );
}

#[test]
fn prs_start_help() {
    case("prs-start-help", &["prs", "start", "--help"], 0);
}

#[test]
fn prs_start_json() {
    case(
        "prs-start-json",
        &["prs", "start", "lantern-cove", "x", "--json"],
        2,
    );
}

#[test]
fn prs_text() {
    case("prs-text", &["prs"], 0);
}

#[test]
fn prs_verdict_help() {
    case("prs-verdict-help", &["prs", "verdict", "--help"], 0);
}

#[test]
fn prs_verdict_json() {
    case(
        "prs-verdict-json",
        &[
            "prs",
            "verdict",
            "lantern-cove",
            "--thread",
            "x",
            "--state",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn prs_voice_help() {
    case("prs-voice-help", &["prs", "voice", "--help"], 0);
}

#[test]
fn prs_voice_json() {
    case("prs-voice-json", &["prs", "voice", "--json"], 0);
}

#[test]
fn prs_voice_text() {
    case("prs-voice-text", &["prs", "voice"], 0);
}
