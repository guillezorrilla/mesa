//! The app cases of `mesa interrupt` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};

#[test]
fn interrupt_help() {
    case("interrupt-help", &["interrupt", "--help"], 0);
}

#[test]
fn interrupt_json() {
    case("interrupt-json", &["interrupt", "b2c3d4e5", "--json"], 3);
}

#[test]
fn interrupt_text() {
    case("interrupt-text", &["interrupt", "b2c3d4e5"], 3);
}

/// A session in Terminal view gets Esc in its window, as a person presses it.
#[test]
fn interrupt_presses_escape_in_a_terminal_session() {
    let live = Live::new();
    let window = live.window("cat -v");
    live.session(
        "c0de1357",
        serde_json::json!({"tmux": {"socket": "mesa", "session": "mesa", "window": window}}),
    );
    let done = live.json(&["interrupt", "c0de1357", "--json"], &[]);
    assert_eq!(done["data"]["interrupted"], true, "{done}");
    let started = std::time::Instant::now();
    loop {
        let pane = live.tmux(&["-L", "mesa-default", "capture-pane", "-p", "-t", &window]);
        if String::from_utf8_lossy(&pane.stdout).contains("^[") {
            break;
        }
        assert!(started.elapsed().as_secs() < 10, "{pane:?}");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
