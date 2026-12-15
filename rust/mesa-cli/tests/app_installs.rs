//! The app cases of `mesa installs` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn installs_help() {
    case("installs-help", &["installs", "--help"], 0);
}

#[test]
fn installs_json() {
    case("installs-json", &["installs", "--json"], 0);
}

#[test]
fn installs_off_json() {
    case("installs-off-json", &["installs", "off", "--json"], 0);
}

#[test]
fn installs_on_json() {
    case("installs-on-json", &["installs", "on", "--json"], 0);
}

#[test]
fn installs_text() {
    case("installs-text", &["installs"], 0);
}
