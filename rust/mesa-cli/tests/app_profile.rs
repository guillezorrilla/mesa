//! The app cases of `mesa profile` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn profile_create_exists_json() {
    case(
        "profile-create-exists-json",
        &["profile", "create", "default", "--new-vault", "--json"],
        2,
    );
}

#[test]
fn profile_create_help() {
    case("profile-create-help", &["profile", "create", "--help"], 0);
}

#[test]
fn profile_create_json() {
    case(
        "profile-create-json",
        &["profile", "create", "x", "--json"],
        2,
    );
}

#[test]
fn profile_help() {
    case("profile-help", &["profile", "--help"], 0);
}

#[test]
fn profile_json() {
    case("profile-json", &["profile", "--json"], 0);
}

#[test]
fn profile_list_help() {
    case("profile-list-help", &["profile", "list", "--help"], 0);
}

#[test]
fn profile_list_json() {
    case("profile-list-json", &["profile", "list", "--json"], 0);
}

#[test]
fn profile_list_other_json() {
    case(
        "profile-list-other-json",
        &["--profile", "work", "profile", "list", "--json"],
        0,
    );
}

#[test]
fn profile_list_text() {
    case("profile-list-text", &["profile", "list"], 0);
}

#[test]
fn profile_remove_help() {
    case("profile-remove-help", &["profile", "remove", "--help"], 0);
}

#[test]
fn profile_remove_json() {
    case(
        "profile-remove-json",
        &["profile", "remove", "x", "--json"],
        2,
    );
}

#[test]
fn profile_remove_self_json() {
    case(
        "profile-remove-self-json",
        &["profile", "remove", "default", "--yes", "--json"],
        2,
    );
}

#[test]
fn profile_remove_text() {
    case("profile-remove-text", &["profile", "remove", "x"], 2);
}

#[test]
fn profile_rename_help() {
    case("profile-rename-help", &["profile", "rename", "--help"], 0);
}

#[test]
fn profile_rename_json() {
    case(
        "profile-rename-json",
        &["profile", "rename", "x", "x", "--json"],
        3,
    );
}

#[test]
fn profile_rename_taken_json() {
    case(
        "profile-rename-taken-json",
        &["profile", "rename", "default", "default", "--json"],
        2,
    );
}

#[test]
fn profile_rename_text() {
    case(
        "profile-rename-text",
        &["profile", "rename", "nope", "y"],
        3,
    );
}

#[test]
fn profile_text() {
    case("profile-text", &["profile"], 0);
}

#[test]
fn profile_use_missing_json() {
    case(
        "profile-use-missing-json",
        &["profile", "use", "nope", "--json"],
        3,
    );
}
