//! The app cases of `mesa queue` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn queue_list_help() {
    case("queue-list-help", &["queue", "list", "--help"], 0);
}

#[test]
fn queue_list_json() {
    case("queue-list-json", &["queue", "list", "--json"], 0);
}

#[test]
fn queue_list_text() {
    case("queue-list-text", &["queue", "list"], 0);
}

#[test]
fn queue_remove_help() {
    case("queue-remove-help", &["queue", "remove", "--help"], 0);
}

#[test]
fn queue_remove_json() {
    case("queue-remove-json", &["queue", "remove", "x", "--json"], 3);
}

#[test]
fn queue_remove_none_json() {
    case(
        "queue-remove-none-json",
        &["queue", "remove", "q1", "--json"],
        3,
    );
}
