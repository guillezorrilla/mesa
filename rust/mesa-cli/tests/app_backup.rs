//! The app cases of `mesa backup` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn backup_create_help() {
    case("backup-create-help", &["backup", "create", "--help"], 0);
}

#[test]
fn backup_create_json() {
    case("backup-create-json", &["backup", "create", "--json"], 0);
}

#[test]
fn backup_restore_exists_json() {
    case(
        "backup-restore-exists-json",
        &[
            "backup",
            "restore",
            "x.tgz",
            "--profile",
            "default",
            "--json",
        ],
        2,
    );
}

#[test]
fn backup_restore_help() {
    case("backup-restore-help", &["backup", "restore", "--help"], 0);
}

#[test]
fn backup_restore_json() {
    case(
        "backup-restore-json",
        &["backup", "restore", "x", "--vault", "x", "--json"],
        2,
    );
}

#[test]
fn backup_restore_required_json() {
    case(
        "backup-restore-required-json",
        &["backup", "restore", "x", "--json"],
        2,
    );
}
