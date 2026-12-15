//! The app cases of `mesa projects` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn projects_clone_bad_link_json() {
    case(
        "projects-clone-bad-link-json",
        &[
            "projects",
            "clone",
            "mesa://other?url=https://example.test/x.git",
            "--json",
        ],
        2,
    );
}

#[test]
fn projects_clone_credentials_json() {
    case(
        "projects-clone-credentials-json",
        &[
            "projects",
            "clone",
            "https://u:p@example.test/x.git",
            "--json",
        ],
        2,
    );
}

#[test]
fn projects_clone_help() {
    case("projects-clone-help", &["projects", "clone", "--help"], 0);
}

#[test]
fn projects_clone_json() {
    case(
        "projects-clone-json",
        &["projects", "clone", "x", "--json"],
        2,
    );
}

#[test]
fn projects_clone_text() {
    case(
        "projects-clone-text",
        &["projects", "clone", "tide-tables"],
        2,
    );
}

#[test]
fn projects_discover_help() {
    case(
        "projects-discover-help",
        &["projects", "discover", "--help"],
        0,
    );
}

#[test]
fn projects_discover_json() {
    case(
        "projects-discover-json",
        &["projects", "discover", "README.md", "--json"],
        3,
    );
}

#[test]
fn projects_discover_text() {
    case(
        "projects-discover-text",
        &["projects", "discover", "nope"],
        3,
    );
}

#[test]
fn projects_help() {
    case("projects-help", &["projects", "--help"], 0);
}

#[test]
fn projects_json() {
    case("projects-json", &["projects", "--json"], 0);
}

#[test]
fn projects_no_profile_json() {
    case(
        "projects-no-profile-json",
        &["--profile", "work", "projects", "--json"],
        3,
    );
}

#[test]
fn projects_set_fetch_json() {
    case(
        "projects-set-fetch-json",
        &[
            "projects",
            "set",
            "lantern-cove",
            "worktrees.fetch",
            "true",
            "--json",
        ],
        0,
    );
}

#[test]
fn projects_set_help() {
    case("projects-set-help", &["projects", "set", "--help"], 0);
}

#[test]
fn projects_set_json() {
    case(
        "projects-set-json",
        &["projects", "set", "lantern-cove", "README.md", "--json"],
        2,
    );
}

#[test]
fn projects_set_unknown_path_json() {
    case(
        "projects-set-unknown-path-json",
        &[
            "projects",
            "set",
            "lantern-cove",
            "bogus.path",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn projects_set_unset_json() {
    case(
        "projects-set-unset-json",
        &[
            "projects",
            "set",
            "lantern-cove",
            "logs.panel",
            "--unset",
            "--json",
        ],
        0,
    );
}

#[test]
fn projects_sort_bogus_json() {
    case(
        "projects-sort-bogus-json",
        &["projects", "--sort", "bogus", "--json"],
        2,
    );
}

#[test]
fn projects_sort_name_text() {
    case(
        "projects-sort-name-text",
        &["projects", "--sort", "name"],
        0,
    );
}

#[test]
fn projects_text() {
    case("projects-text", &["projects"], 0);
}

#[test]
fn projects_trust_help() {
    case("projects-trust-help", &["projects", "trust", "--help"], 0);
}

#[test]
fn projects_trust_json() {
    case(
        "projects-trust-json",
        &["projects", "trust", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn projects_trust_stale_expect_json() {
    case(
        "projects-trust-stale-expect-json",
        &[
            "projects",
            "trust",
            "lantern-cove",
            "--expect",
            "0000000000000000000000000000000000000000000000000000000000000000",
            "--json",
        ],
        2,
    );
}

#[test]
fn projects_trust_text() {
    case(
        "projects-trust-text",
        &["projects", "trust", "lantern-cove"],
        0,
    );
}

#[test]
fn projects_update_help() {
    case("projects-update-help", &["projects", "update", "--help"], 0);
}

#[test]
fn projects_update_json() {
    case(
        "projects-update-json",
        &["projects", "update", "x", "--json"],
        2,
    );
}

#[test]
fn projects_update_text() {
    case(
        "projects-update-text",
        &["projects", "update", "lantern-cove"],
        2,
    );
}

#[test]
fn projects_visit_help() {
    case("projects-visit-help", &["projects", "visit", "--help"], 0);
}

#[test]
fn projects_visit_json() {
    case(
        "projects-visit-json",
        &["projects", "visit", "x", "--json"],
        3,
    );
}

#[test]
fn projects_visit_unknown_text() {
    case(
        "projects-visit-unknown-text",
        &["projects", "visit", "nowhere"],
        3,
    );
}

#[test]
fn unknown_option_json() {
    case("unknown-option-json", &["projects", "--bogus", "--json"], 2);
}

#[test]
fn unknown_short_text() {
    case("unknown-short-text", &["projects", "-x"], 2);
}
