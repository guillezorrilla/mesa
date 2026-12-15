//! The app cases of `mesa notifications` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn notifications_clear_all_json() {
    case(
        "notifications-clear-all-json",
        &["notifications", "clear", "--all", "--json"],
        0,
    );
}

#[test]
fn notifications_clear_all_text() {
    case(
        "notifications-clear-all-text",
        &["notifications", "clear", "--all"],
        0,
    );
}

#[test]
fn notifications_clear_help() {
    case(
        "notifications-clear-help",
        &["notifications", "clear", "--help"],
        0,
    );
}

#[test]
fn notifications_clear_json() {
    case(
        "notifications-clear-json",
        &["notifications", "clear", "--json"],
        2,
    );
}

#[test]
fn notifications_clear_text() {
    case("notifications-clear-text", &["notifications", "clear"], 2);
}

#[test]
fn notifications_deliver_help() {
    case(
        "notifications-deliver-help",
        &["notifications", "deliver", "--help"],
        0,
    );
}

#[test]
fn notifications_deliver_json() {
    case(
        "notifications-deliver-json",
        &["notifications", "deliver", "--json"],
        0,
    );
}

#[test]
fn notifications_delivered_gate_json() {
    case(
        "notifications-delivered-gate-json",
        &[
            "notifications",
            "delivered",
            "2026-11-01T09:06:00.000Z:gate:g-tide0001",
            "--json",
        ],
        0,
    );
}

#[test]
fn notifications_delivered_help() {
    case(
        "notifications-delivered-help",
        &["notifications", "delivered", "--help"],
        0,
    );
}

#[test]
fn notifications_delivered_json() {
    case(
        "notifications-delivered-json",
        &["notifications", "delivered", "x", "--json"],
        3,
    );
}

#[test]
fn notifications_delivery_claim_json() {
    case(
        "notifications-delivery-claim-json",
        &["notifications", "delivery", "--claim", "--json"],
        0,
    );
}

#[test]
fn notifications_delivery_help() {
    case(
        "notifications-delivery-help",
        &["notifications", "delivery", "--help"],
        0,
    );
}

#[test]
fn notifications_delivery_json() {
    case(
        "notifications-delivery-json",
        &["notifications", "delivery", "--json"],
        0,
    );
}

#[test]
fn notifications_help() {
    case("notifications-help", &["notifications", "--help"], 0);
}

#[test]
fn notifications_json() {
    case("notifications-json", &["notifications", "--json"], 0);
}

#[test]
fn notifications_read_all_json() {
    case(
        "notifications-read-all-json",
        &["notifications", "read", "--all", "--json"],
        0,
    );
}

#[test]
fn notifications_read_gate_json() {
    case(
        "notifications-read-gate-json",
        &[
            "notifications",
            "read",
            "2026-11-01T09:06:00.000Z:gate:g-tide0001",
            "--json",
        ],
        0,
    );
}

#[test]
fn notifications_read_help() {
    case(
        "notifications-read-help",
        &["notifications", "read", "--help"],
        0,
    );
}

#[test]
fn notifications_read_json() {
    case(
        "notifications-read-json",
        &["notifications", "read", "--json"],
        2,
    );
}

#[test]
fn notifications_text() {
    case("notifications-text", &["notifications"], 0);
}
