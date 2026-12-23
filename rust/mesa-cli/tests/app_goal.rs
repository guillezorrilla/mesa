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

/// Of a process that had this one's number before.
#[test]
fn a_folder_left_by_an_earlier_run_is_emptied() {
    use std::os::unix::fs::PermissionsExt;
    let live = common::Live::new();
    let left = live.root.join("left");
    let version = left.join("template/version");
    std::fs::create_dir_all(&version).unwrap();
    std::fs::write(version.join("SKILL.md"), "old").unwrap();
    std::fs::set_permissions(&version, PermissionsExt::from_mode(0o555)).unwrap();
    common::emptied(&left);
    assert_eq!(std::fs::read_dir(&left).unwrap().count(), 0);
}
