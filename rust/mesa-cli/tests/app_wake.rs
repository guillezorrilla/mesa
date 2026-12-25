//! The app cases of `mesa wake` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::bots::{CLAUDE, once, record};
use common::{Live, case};
use serde_json::json;

#[test]
fn wake_help() {
    case("wake-help", &["wake", "--help"], 0);
}

#[test]
fn wake_json() {
    case("wake-json", &["wake", "b2c3d4e5", "--json"], 3);
}

#[test]
fn wake_unknown_text() {
    case("wake-unknown-text", &["wake", "b2c3d4e5"], 3);
}

/// A wake is the same run going on, so a review that posts still does, unlike one that is resumed.
#[test]
fn a_review_wakes_in_the_mode_it_was_started_in() {
    let conversation = "5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11";
    for (id, mode) in [("fe000001", "drafts"), ("fe000002", "post")] {
        let live = Live::new();
        live.tool("claude", CLAUDE);
        live.window("sleep 60");
        let review = json!({"pr": 12, "round": 1, "mode": mode, "head": "4".repeat(40)});
        live.session(
            id,
            json!({"review": review, "agentSessionId": conversation,
                "tmux": {"socket": "mesa", "session": "mesa", "window": format!("claude-{id}")},
                "sleeping": {"at": "2026-01-01T11:00:00.000Z"}}),
        );
        let woke = live.json(&["wake", id, "--json"], &[]);
        assert_eq!(woke["data"]["review"], review, "{woke}");
        assert_eq!(record(&live, id)["review"], review);
        // Its guard comes back with it.
        let argv = once(&live, &format!("argv-{id}"), "mesa prs finish");
        assert!(argv.contains("Bash(mesa prs finish:*)"), "{argv}");
        assert!(argv.contains(conversation), "{argv}");
    }
}
