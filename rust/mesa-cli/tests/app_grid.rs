//! The app cases of `mesa grid` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn grid_help() {
    case("grid-help", &["grid", "--help"], 0);
}

#[test]
fn grid_json() {
    case("grid-json", &["grid", "--json"], 0);
}

#[test]
fn grid_no_profile_json() {
    case(
        "grid-no-profile-json",
        &["--profile", "work", "grid", "--json"],
        3,
    );
}

#[test]
fn grid_remove_help() {
    case("grid-remove-help", &["grid", "remove", "--help"], 0);
}

#[test]
fn grid_remove_json() {
    case("grid-remove-json", &["grid", "remove", "x", "--json"], 3);
}

#[test]
fn grid_remove_text() {
    case("grid-remove-text", &["grid", "remove", "x"], 3);
}

#[test]
fn grid_save_help() {
    case("grid-save-help", &["grid", "save", "--help"], 0);
}

#[test]
fn grid_save_json() {
    case("grid-save-json", &["grid", "save", "x", "--json"], 2);
}

#[test]
fn grid_save_name_json() {
    case("grid-save-name-json", &["grid", "save", " ", "--json"], 2);
}

#[test]
fn grid_text() {
    case("grid-text", &["grid"], 0);
}
