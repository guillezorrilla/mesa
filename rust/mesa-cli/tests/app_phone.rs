//! The app cases of `mesa phone` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_008_phone() {
    case("example-008-phone", &["phone", "pair"], 1);
}

#[test]
fn phone_beta_json() {
    case("phone-beta-json", &["phone", "beta", "--json"], 0);
}

#[test]
fn phone_beta_text() {
    case("phone-beta-text", &["phone", "beta"], 0);
}

#[test]
fn phone_push_json() {
    case("phone-push-json", &["phone", "push", "--json"], 0);
}

#[test]
fn phone_push_test_json() {
    case("phone-push-test-json", &["phone", "push-test", "--json"], 2);
}

#[test]
fn phone_serve_json() {
    case("phone-serve-json", &["phone", "serve", "--json"], 0);
}

#[test]
fn phone_status_help() {
    case("phone-status-help", &["phone", "status", "--help"], 0);
}

#[test]
fn phone_status_json() {
    case("phone-status-json", &["phone", "status", "--json"], 0);
}

#[test]
fn phone_unpair_help() {
    case("phone-unpair-help", &["phone", "unpair", "--help"], 0);
}

#[test]
fn phone_unpair_json() {
    case("phone-unpair-json", &["phone", "unpair", "--json"], 0);
}

#[test]
fn phone_unpair_text() {
    case("phone-unpair-text", &["phone", "unpair"], 0);
}
