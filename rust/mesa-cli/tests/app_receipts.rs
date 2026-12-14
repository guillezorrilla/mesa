//! The app cases of `mesa receipts` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn receipts_help() {
    case("receipts-help", &["receipts", "--help"], 0);
}

#[test]
fn receipts_json() {
    case("receipts-json", &["receipts", "--json"], 0);
}

#[test]
fn receipts_list_json() {
    case("receipts-list-json", &["receipts", "--json"], 0);
}

#[test]
fn receipts_list_text() {
    case("receipts-list-text", &["receipts"], 0);
}

#[test]
fn receipts_project_json() {
    case(
        "receipts-project-json",
        &["receipts", "--project", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn receipts_show_help() {
    case("receipts-show-help", &["receipts", "show", "--help"], 0);
}

#[test]
fn receipts_show_json() {
    case(
        "receipts-show-json",
        &["receipts", "show", "x", "--json"],
        3,
    );
}

#[test]
fn receipts_show_one_json() {
    case(
        "receipts-show-one-json",
        &["receipts", "show", "01KDXA0000000000000000000A", "--json"],
        0,
    );
}
