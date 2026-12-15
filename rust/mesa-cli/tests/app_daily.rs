//! The app cases of `mesa daily` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn daily_bad_date_json() {
    case(
        "daily-bad-date-json",
        &["daily", "--date", "2023-02-29", "--json"],
        2,
    );
}

#[test]
fn daily_bad_date_text() {
    case("daily-bad-date-text", &["daily", "--date", "2026-1-01"], 2);
}

#[test]
fn daily_date_json() {
    case(
        "daily-date-json",
        &["daily", "--date", "2020-02-29", "--json"],
        0,
    );
}

#[test]
fn daily_help() {
    case("daily-help", &["daily", "--help"], 0);
}

#[test]
fn daily_json() {
    case("daily-json", &["daily", "--json"], 0);
}

#[test]
fn daily_receipts_json() {
    case(
        "daily-receipts-json",
        &["daily", "--date", "2026-01-01", "--json"],
        0,
    );
}

#[test]
fn daily_receipts_text() {
    case("daily-receipts-text", &["daily", "--date", "2026-01-01"], 0);
}

#[test]
fn daily_text() {
    case("daily-text", &["daily"], 0);
}
