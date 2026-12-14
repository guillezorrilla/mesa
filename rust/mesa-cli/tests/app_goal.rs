//! The app cases of `mesa goal` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn goal_extra_json() {
    case(
        "goal-extra-json",
        &["goal", "a1b2c3d4", "b2c3d4e5", "--json"],
        2,
    );
}

#[test]
fn goal_help() {
    case("goal-help", &["goal", "--help"], 0);
}

#[test]
fn goal_json() {
    case("goal-json", &["goal", "b2c3d4e5", "--json"], 3);
}

#[test]
fn goal_profile_json() {
    case(
        "goal-profile-json",
        &["--profile", "work", "goal", "b2c3d4e5", "--json"],
        3,
    );
}
