//! The app cases of `mesa register` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn register_help() {
    case("register-help", &["register", "--help"], 0);
}

#[test]
fn register_json() {
    case("register-json", &["register", "README.md", "--json"], 3);
}

#[test]
fn register_missing_json() {
    case(
        "register-missing-json",
        &["register", "/nowhere/at/all", "--json"],
        3,
    );
}
