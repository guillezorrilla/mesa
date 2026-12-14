//! The app cases of `mesa import` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn import_goal_both_json() {
    case(
        "import-goal-both-json",
        &[
            "import",
            "goal",
            "x",
            "--project",
            "nowhere",
            "--prompt",
            "p",
            "--no-prompt",
            "--json",
        ],
        2,
    );
}

#[test]
fn import_goal_help() {
    case("import-goal-help", &["import", "goal", "--help"], 0);
}

#[test]
fn import_goal_json() {
    case(
        "import-goal-json",
        &["import", "goal", "x", "--project", "x", "--json"],
        3,
    );
}

#[test]
fn import_goal_unknown_text() {
    case(
        "import-goal-unknown-text",
        &["import", "goal", "x", "--project", "nowhere"],
        3,
    );
}

#[test]
fn import_help() {
    case("import-help", &["import", "--help"], 0);
}

#[test]
fn import_json() {
    case("import-json", &["import", "--project", "x", "--json"], 2);
}

#[test]
fn import_list_help() {
    case("import-list-help", &["import", "list", "--help"], 0);
}

#[test]
fn import_list_json() {
    case(
        "import-list-json",
        &["import", "list", "--project", "x", "--json"],
        3,
    );
}

#[test]
fn import_list_no_profile_text() {
    case(
        "import-list-no-profile-text",
        &["--profile", "work", "import", "list", "--project", "nope"],
        3,
    );
}

#[test]
fn import_list_project_json() {
    case(
        "import-list-project-json",
        &["import", "list", "--project", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn import_no_links_text() {
    case(
        "import-no-links-text",
        &["import", "--project", "lantern-cove"],
        2,
    );
}

#[test]
fn import_refresh_help() {
    case("import-refresh-help", &["import", "refresh", "--help"], 0);
}

#[test]
fn import_refresh_json() {
    case(
        "import-refresh-json",
        &["import", "refresh", "--project", "x", "--json"],
        3,
    );
}

#[test]
fn import_refresh_nothing_json() {
    case(
        "import-refresh-nothing-json",
        &[
            "import",
            "refresh",
            "--project",
            "lantern-cove",
            "--no-notes",
            "--json",
        ],
        2,
    );
}

#[test]
fn import_status_help() {
    case("import-status-help", &["import", "status", "--help"], 0);
}

#[test]
fn import_status_json() {
    case(
        "import-status-json",
        &["import", "status", "--project", "x", "--json"],
        3,
    );
}

#[test]
fn import_status_project_json() {
    case(
        "import-status-project-json",
        &["import", "status", "--project", "lantern-cove", "--json"],
        0,
    );
}
