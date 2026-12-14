//! The app cases of `mesa statusline` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn statusline_help() {
    case("statusline-help", &["statusline", "--help"], 0);
}

#[test]
fn statusline_json() {
    case("statusline-json", &["statusline", "--json"], 0);
}

#[test]
fn statusline_payload_json() {
    case("statusline-payload-json", &["statusline", "--json"], 0);
}

#[test]
fn statusline_text() {
    case("statusline-text", &["statusline"], 0);
}
