//! The app cases of `mesa sidebar` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn sidebar_tabs_help() {
    case("sidebar-tabs-help", &["sidebar", "tabs", "--help"], 0);
}

#[test]
fn sidebar_tabs_json() {
    case("sidebar-tabs-json", &["sidebar", "tabs", "--json"], 0);
}

#[test]
fn sidebar_tabs_text() {
    case("sidebar-tabs-text", &["sidebar", "tabs"], 0);
}

#[test]
fn sidebar_tabs_two_json() {
    case(
        "sidebar-tabs-two-json",
        &[
            "sidebar", "tabs", "--show", "git", "--hide", "files", "--json",
        ],
        2,
    );
}
