//! The app cases of `mesa review` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn review_change_preview_help() {
    case(
        "review-change-preview-help",
        &["review", "change-preview", "--help"],
        0,
    );
}

#[test]
fn review_change_preview_json() {
    case(
        "review-change-preview-json",
        &[
            "review",
            "change-preview",
            "b2c3d4e5",
            "--path",
            "x",
            "--source",
            "x",
            "--revision",
            "x",
            "--selection-profile",
            "x",
            "--hunk",
            "x",
            "--comment",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn review_change_send_help() {
    case(
        "review-change-send-help",
        &["review", "change-send", "--help"],
        0,
    );
}

#[test]
fn review_change_send_json() {
    case(
        "review-change-send-json",
        &[
            "review",
            "change-send",
            "b2c3d4e5",
            "--path",
            "x",
            "--source",
            "x",
            "--revision",
            "x",
            "--selection-profile",
            "x",
            "--hunk",
            "x",
            "--comment",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn review_changes_help() {
    case("review-changes-help", &["review", "changes", "--help"], 0);
}

#[test]
fn review_changes_json() {
    case(
        "review-changes-json",
        &["review", "changes", "b2c3d4e5", "README.md", "--json"],
        3,
    );
}

#[test]
fn review_notes_add_end_json() {
    case(
        "review-notes-add-end-json",
        &[
            "review", "notes", "add", "b2c3d4e5", "--path", "x", "--line", "3", "--end", "x",
            "--text", "x", "--json",
        ],
        2,
    );
}

#[test]
fn review_notes_add_help() {
    case(
        "review-notes-add-help",
        &["review", "notes", "add", "--help"],
        0,
    );
}

#[test]
fn review_notes_add_json() {
    case(
        "review-notes-add-json",
        &[
            "review", "notes", "add", "b2c3d4e5", "--path", "x", "--line", "x", "--text", "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn review_notes_clear_help() {
    case(
        "review-notes-clear-help",
        &["review", "notes", "clear", "--help"],
        0,
    );
}

#[test]
fn review_notes_clear_json() {
    case(
        "review-notes-clear-json",
        &["review", "notes", "clear", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn review_notes_edit_help() {
    case(
        "review-notes-edit-help",
        &["review", "notes", "edit", "--help"],
        0,
    );
}

#[test]
fn review_notes_edit_json() {
    case(
        "review-notes-edit-json",
        &[
            "review", "notes", "edit", "b2c3d4e5", "x", "--text", "x", "--json",
        ],
        3,
    );
}

#[test]
fn review_notes_help() {
    case("review-notes-help", &["review", "notes", "--help"], 0);
}

#[test]
fn review_notes_json() {
    case(
        "review-notes-json",
        &["review", "notes", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn review_notes_remove_help() {
    case(
        "review-notes-remove-help",
        &["review", "notes", "remove", "--help"],
        0,
    );
}

#[test]
fn review_notes_remove_json() {
    case(
        "review-notes-remove-json",
        &["review", "notes", "remove", "b2c3d4e5", "x", "--json"],
        3,
    );
}

#[test]
fn review_notes_resolve_help() {
    case(
        "review-notes-resolve-help",
        &["review", "notes", "resolve", "--help"],
        0,
    );
}

#[test]
fn review_notes_resolve_json() {
    case(
        "review-notes-resolve-json",
        &["review", "notes", "resolve", "b2c3d4e5", "x", "--json"],
        3,
    );
}

#[test]
fn review_notes_send_help() {
    case(
        "review-notes-send-help",
        &["review", "notes", "send", "--help"],
        0,
    );
}

#[test]
fn review_notes_send_json() {
    case(
        "review-notes-send-json",
        &["review", "notes", "send", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn review_notes_unknown_text() {
    case(
        "review-notes-unknown-text",
        &["review", "notes", "b2c3d4e5"],
        3,
    );
}

#[test]
fn review_preview_help() {
    case("review-preview-help", &["review", "preview", "--help"], 0);
}

#[test]
fn review_preview_json() {
    case(
        "review-preview-json",
        &[
            "review",
            "preview",
            "b2c3d4e5",
            "--source",
            "x",
            "--revision",
            "x",
            "--selection-profile",
            "x",
            "--start",
            "x",
            "--end",
            "x",
            "--comment",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn review_preview_other_json() {
    case(
        "review-preview-other-json",
        &[
            "review",
            "preview",
            "zzzz9999",
            "--selection-profile",
            "other",
            "--json",
        ],
        2,
    );
}

#[test]
fn review_responses_help() {
    case(
        "review-responses-help",
        &["review", "responses", "--help"],
        0,
    );
}

#[test]
fn review_responses_json() {
    case(
        "review-responses-json",
        &["review", "responses", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn review_send_help() {
    case("review-send-help", &["review", "send", "--help"], 0);
}

#[test]
fn review_send_json() {
    case(
        "review-send-json",
        &[
            "review",
            "send",
            "b2c3d4e5",
            "--source",
            "x",
            "--revision",
            "x",
            "--selection-profile",
            "x",
            "--start",
            "x",
            "--end",
            "x",
            "--comment",
            "x",
            "--json",
        ],
        2,
    );
}
