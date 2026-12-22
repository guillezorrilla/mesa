//! The app cases of `mesa stop` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};
use serde_json::json;

#[test]
fn stop_descendants_alone_text() {
    case(
        "stop-descendants-alone-text",
        &["stop", "b2c3d4e5", "--descendants"],
        2,
    );
}

#[test]
fn stop_descendants_unknown_json() {
    case(
        "stop-descendants-unknown-json",
        &[
            "stop",
            "b2c3d4e5",
            "--descendants",
            "--expect",
            "b2c3d4e5",
            "--json",
        ],
        3,
    );
}

#[test]
fn stop_help() {
    case("stop-help", &["stop", "--help"], 0);
}

#[test]
fn stop_json() {
    case("stop-json", &["stop", "b2c3d4e5", "--json"], 3);
}

#[test]
fn stop_unknown_text() {
    case("stop-unknown-text", &["stop", "b2c3d4e5"], 3);
}

/// A window lookup that fails says why, not that tmux did not answer.
#[test]
fn stop_says_why_tmux_failed() {
    let live = Live::new();
    live.session("b2c3d4e5", json!({}));
    live.tool("tmux", "echo 'server exited unexpectedly' >&2; exit 1");
    let refused = live.said(&["stop", "b2c3d4e5", "--json"], "", &[]);
    assert_eq!(
        refused["error"]["message"],
        "could not list tmux windows: server exited unexpectedly"
    );
}
