//! The app cases of `mesa about` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn about_help() {
    case("about-help", &["about", "--help"], 0);
}

#[test]
fn about_json() {
    case("about-json", &["about", "--json"], 0);
}

#[test]
fn about_licenses_help() {
    case("about-licenses-help", &["about", "licenses", "--help"], 0);
}

#[test]
fn about_licenses_json() {
    case("about-licenses-json", &["about", "licenses", "--json"], 0);
}

#[test]
fn about_licenses_text() {
    case("about-licenses-text", &["about", "licenses"], 0);
}

#[test]
fn about_text() {
    case("about-text", &["about"], 0);
}
