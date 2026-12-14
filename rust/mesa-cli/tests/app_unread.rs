//! The app cases of `mesa unread` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn unread_help() {
    case("unread-help", &["unread", "--help"], 0);
}

#[test]
fn unread_json() {
    case("unread-json", &["unread", "b2c3d4e5", "--json"], 3);
}

#[test]
fn unread_text() {
    case("unread-text", &["unread", "b2c3d4e5"], 3);
}
