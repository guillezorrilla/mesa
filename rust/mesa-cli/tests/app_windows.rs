//! The app cases of `mesa windows` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};
use serde_json::Value;

#[test]
fn windows_help() {
    case("windows-help", &["windows", "--help"], 0);
}

#[test]
fn windows_json() {
    case("windows-json", &["windows", "--json"], 0);
}

#[test]
fn windows_project_json() {
    case(
        "windows-project-json",
        &["windows", "lantern-cove", "--json"],
        0,
    );
}

/// tmux 3.8 names no pid for a pane whose process exited: its window is listed all the same.
#[test]
fn windows_exited_without_a_pid() {
    let live = Live::new();
    live.tool(
        "tmux",
        r"printf 'lantern-cove\t0\tclaude-a1b2c3d4\t\tclaude\t\t1767261600\t1\t0\t\tlatest\n'",
    );
    let listed = live.json(&["windows", "--json"], &[]);
    assert_eq!(listed["data"][0]["dead"], true, "{listed}");
    assert_eq!(listed["data"][0]["panePid"], Value::Null, "{listed}");
}

#[test]
fn windows_text() {
    case("windows-text", &["windows"], 0);
}
