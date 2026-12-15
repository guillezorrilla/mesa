//! The app cases of `mesa reports` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn reports_deliver_json() {
    case(
        "reports-deliver-json",
        &["reports", "--deliver", "--json"],
        0,
    );
}

#[test]
fn reports_deliver_text() {
    case("reports-deliver-text", &["reports", "--deliver"], 0);
}

#[test]
fn reports_deny_empty_reason_json() {
    case(
        "reports-deny-empty-reason-json",
        &[
            "reports", "deny", "b2c3d4e5", "--prompt", "p1", "--reason", " ", "--json",
        ],
        2,
    );
}

#[test]
fn reports_deny_unknown_json() {
    case(
        "reports-deny-unknown-json",
        &[
            "reports",
            "deny",
            "nope",
            "--prompt",
            "p1",
            "--reason",
            "Run the tide tests instead",
            "--json",
        ],
        3,
    );
}

#[test]
fn reports_allow_unknown_text() {
    case(
        "reports-allow-unknown-text",
        &[
            "reports",
            "allow",
            "nope",
            "--prompt",
            "p1",
            "--reason",
            "The task runs the tide tests",
        ],
        3,
    );
}

#[test]
fn reports_help() {
    case("reports-help", &["reports", "--help"], 0);
}

#[test]
fn reports_json() {
    case("reports-json", &["reports", "--json"], 0);
}

#[test]
fn reports_reply_help() {
    case("reports-reply-help", &["reports", "reply", "--help"], 0);
}

#[test]
fn reports_reply_json() {
    case(
        "reports-reply-json",
        &["reports", "reply", "x", "x", "--json"],
        3,
    );
}

#[test]
fn reports_reply_none_text() {
    case(
        "reports-reply-none-text",
        &["reports", "reply", "q1", "yes"],
        3,
    );
}

#[test]
fn reports_session_json() {
    case(
        "reports-session-json",
        &["reports", "abcd1234", "--json"],
        3,
    );
}

#[test]
fn reports_text() {
    case("reports-text", &["reports"], 0);
}
