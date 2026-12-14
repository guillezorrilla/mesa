//! The app cases of `mesa doctor` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn doctor_fix_json() {
    case("doctor-fix-json", &["doctor", "--fix", "--json"], 3);
}

#[test]
fn doctor_help() {
    case("doctor-help", &["doctor", "--help"], 0);
}

#[test]
fn doctor_install_unknown_json() {
    case(
        "doctor-install-unknown-json",
        &["doctor", "install", "nope", "--json"],
        2,
    );
}

#[test]
fn doctor_json() {
    case("doctor-json", &["doctor", "--json"], 3);
}

#[test]
fn doctor_other_profile_json() {
    case(
        "doctor-other-profile-json",
        &["doctor", "--profile", "nope", "--json"],
        3,
    );
}

#[test]
fn example_001_doctor() {
    case("example-001-doctor", &["doctor"], 3);
}
