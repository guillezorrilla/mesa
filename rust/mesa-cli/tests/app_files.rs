//! The app cases of `mesa files` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn files_create_help() {
    case("files-create-help", &["files", "create", "--help"], 0);
}

#[test]
fn files_create_json() {
    case(
        "files-create-json",
        &["files", "create", "lantern-cove", "README.md", "--json"],
        2,
    );
}

#[test]
fn files_create_missing_parent_json() {
    case(
        "files-create-missing-parent-json",
        &["files", "create", "lantern-cove", "nope/x.md", "--json"],
        3,
    );
}

#[test]
fn files_delete_help() {
    case("files-delete-help", &["files", "delete", "--help"], 0);
}

#[test]
fn files_delete_json() {
    case(
        "files-delete-json",
        &[
            "files",
            "delete",
            "lantern-cove",
            "README.md",
            "--revision",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn files_delete_missing_json() {
    case(
        "files-delete-missing-json",
        &[
            "files",
            "delete",
            "lantern-cove",
            "nope.md",
            "--revision",
            "x",
            "--json",
        ],
        3,
    );
}

#[test]
fn files_link_help() {
    case("files-link-help", &["files", "link", "--help"], 0);
}

#[test]
fn files_link_json() {
    case(
        "files-link-json",
        &["files", "link", "b2c3d4e5", "x", "--json"],
        3,
    );
}

#[test]
fn files_open_help() {
    case("files-open-help", &["files", "open", "--help"], 0);
}

#[test]
fn files_open_json() {
    case(
        "files-open-json",
        &["files", "open", "lantern-cove", "README.md", "--json"],
        2,
    );
}

#[test]
fn files_open_line_json() {
    case(
        "files-open-line-json",
        &[
            "files",
            "open",
            "lantern-cove",
            "README.md",
            "--line",
            "0",
            "--json",
        ],
        2,
    );
}

#[test]
fn files_open_text() {
    case(
        "files-open-text",
        &["files", "open", "lantern-cove", "README.md"],
        2,
    );
}

#[test]
fn files_read_help() {
    case("files-read-help", &["files", "read", "--help"], 0);
}

#[test]
fn files_read_json() {
    case(
        "files-read-json",
        &["files", "read", "lantern-cove", "README.md", "--json"],
        0,
    );
}

#[test]
fn files_read_line_json() {
    case(
        "files-read-line-json",
        &[
            "files",
            "read",
            "lantern-cove",
            "README.md",
            "--line",
            "1",
            "--json",
        ],
        0,
    );
}

#[test]
fn files_read_line_past_text() {
    case(
        "files-read-line-past-text",
        &["files", "read", "lantern-cove", "README.md", "--line", "3"],
        2,
    );
}

#[test]
fn files_read_line_zero_json() {
    case(
        "files-read-line-zero-json",
        &[
            "files",
            "read",
            "lantern-cove",
            "README.md",
            "--line",
            "0",
            "--json",
        ],
        2,
    );
}

#[test]
fn files_read_missing_text() {
    case(
        "files-read-missing-text",
        &["files", "read", "lantern-cove", "docs/tides.md"],
        3,
    );
}

#[test]
fn files_read_text() {
    case(
        "files-read-text",
        &["files", "read", "lantern-cove", "README.md"],
        0,
    );
}

#[test]
fn files_read_traversal_json() {
    case(
        "files-read-traversal-json",
        &["files", "read", "lantern-cove", "../x", "--json"],
        2,
    );
}

#[test]
fn files_read_unknown_json() {
    case(
        "files-read-unknown-json",
        &["files", "read", "nope", "README.md", "--json"],
        3,
    );
}

#[test]
fn files_rename_help() {
    case("files-rename-help", &["files", "rename", "--help"], 0);
}

#[test]
fn files_rename_json() {
    case(
        "files-rename-json",
        &[
            "files",
            "rename",
            "lantern-cove",
            "x",
            "README.md",
            "--revision",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn files_search_blank_json() {
    case(
        "files-search-blank-json",
        &["files", "search", "lantern-cove", " ", "--json"],
        2,
    );
}

#[test]
fn files_search_help() {
    case("files-search-help", &["files", "search", "--help"], 0);
}

#[test]
fn files_search_json() {
    case(
        "files-search-json",
        &["files", "search", "lantern-cove", "hello", "--json"],
        0,
    );
}

#[test]
fn files_search_text() {
    case(
        "files-search-text",
        &["files", "search", "lantern-cove", "M"],
        0,
    );
}

#[test]
fn files_tree_help() {
    case("files-tree-help", &["files", "tree", "--help"], 0);
}

#[test]
fn files_tree_json() {
    case(
        "files-tree-json",
        &["files", "tree", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn files_tree_no_profile_text() {
    case(
        "files-tree-no-profile-text",
        &["--profile", "work", "files", "tree", "lantern-cove"],
        3,
    );
}

#[test]
fn files_tree_text() {
    case("files-tree-text", &["files", "tree", "lantern-cove"], 0);
}

#[test]
fn files_write_help() {
    case("files-write-help", &["files", "write", "--help"], 0);
}

#[test]
fn files_write_json() {
    case(
        "files-write-json",
        &[
            "files",
            "write",
            "lantern-cove",
            "README.md",
            "--text",
            "x",
            "--revision",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn files_write_revision_text() {
    case(
        "files-write-revision-text",
        &[
            "files",
            "write",
            "lantern-cove",
            "README.md",
            "--text",
            "x",
            "--revision",
            "abc",
        ],
        2,
    );
}
