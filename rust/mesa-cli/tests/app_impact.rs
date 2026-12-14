//! The app cases of `mesa impact` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_009_impact() {
    case("example-009-impact", &["impact"], 0);
}

#[test]
fn impact_days_bad_json() {
    case(
        "impact-days-bad-json",
        &["impact", "--days", "x", "--json"],
        2,
    );
}

#[test]
fn impact_days_json() {
    case(
        "impact-days-json",
        &["impact", "--days", "3650", "--json"],
        0,
    );
}

#[test]
fn impact_help() {
    case("impact-help", &["impact", "--help"], 0);
}

#[test]
fn impact_json() {
    case("impact-json", &["impact", "--json"], 0);
}

#[test]
fn impact_mark_help() {
    case("impact-mark-help", &["impact", "mark", "--help"], 0);
}

#[test]
fn impact_mark_json() {
    case("impact-mark-json", &["impact", "mark", "x", "--json"], 3);
}

#[test]
fn impact_mark_none_json() {
    case(
        "impact-mark-none-json",
        &["impact", "mark", "m1", "--json"],
        3,
    );
}

#[test]
fn impact_mark_receipt_json() {
    case(
        "impact-mark-receipt-json",
        &["impact", "mark", "01KDXA0000000000000000000B", "--json"],
        0,
    );
}

#[test]
fn impact_project_json() {
    case(
        "impact-project-json",
        &["impact", "--project", "lantern-cove", "--json"],
        0,
    );
}

#[test]
fn impact_project_unknown_json() {
    case(
        "impact-project-unknown-json",
        &["impact", "--project", "nope", "--json"],
        3,
    );
}

#[test]
fn impact_session_unknown_json() {
    case(
        "impact-session-unknown-json",
        &["impact", "--session", "abcd1234", "--json"],
        3,
    );
}
