//! The app cases of `mesa update` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn update_channel_bad_json() {
    case(
        "update-channel-bad-json",
        &["update", "channel", "nightly", "--json"],
        2,
    );
}

#[test]
fn update_channel_help() {
    case("update-channel-help", &["update", "channel", "--help"], 0);
}

#[test]
fn update_channel_json() {
    case("update-channel-json", &["update", "channel", "--json"], 0);
}

#[test]
fn update_channel_set_beta_json() {
    case(
        "update-channel-set-beta-json",
        &["update", "channel", "beta", "--json"],
        0,
    );
}

#[test]
fn update_channel_text() {
    case("update-channel-text", &["update", "channel"], 0);
}

#[test]
fn update_check_help() {
    case("update-check-help", &["update", "check", "--help"], 0);
}

#[test]
fn update_check_json() {
    case("update-check-json", &["update", "check", "--json"], 1);
}

#[test]
fn update_revoked_help() {
    case("update-revoked-help", &["update", "revoked", "--help"], 0);
}

#[test]
fn update_revoked_json() {
    case("update-revoked-json", &["update", "revoked", "--json"], 0);
}
