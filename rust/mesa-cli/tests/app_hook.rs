//! The app cases of `mesa hook` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn hook_outside_session() {
    case("hook-outside-session", &["hook", "claude", "Stop"], 0);
}

#[test]
fn hook_tmux_other_event_json() {
    case(
        "hook-tmux-other-event-json",
        &[
            "hook",
            "tmux",
            "window-renamed",
            "lantern-cove",
            "claude-b2c3d4e5",
            "--json",
        ],
        0,
    );
}

#[test]
fn hook_tmux_pane_died_no_id_text() {
    case(
        "hook-tmux-pane-died-no-id-text",
        &["hook", "tmux", "pane-died", "lantern-cove", "zsh"],
        0,
    );
}

#[test]
fn hook_tmux_pane_died_unknown_json() {
    case(
        "hook-tmux-pane-died-unknown-json",
        &[
            "hook",
            "tmux",
            "pane-died",
            "lantern-cove",
            "claude-b2c3d4e5",
            "--json",
        ],
        0,
    );
}

#[test]
fn hook_tmux_pane_died_unknown() {
    case(
        "hook-tmux-pane-died-unknown",
        &[
            "hook",
            "tmux",
            "pane-died",
            "lantern-cove",
            "claude-zzzzzzzz",
        ],
        0,
    );
}
