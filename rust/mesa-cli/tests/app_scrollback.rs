//! The app cases of `mesa scrollback` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case, until};
use serde_json::json;

#[test]
fn scrollback_help() {
    case("scrollback-help", &["scrollback", "--help"], 0);
}

#[test]
fn what_a_terminal_has_shown_is_read_with_its_history() {
    let live = Live::new();
    let window = live.window("seq 1 300; printf '\\033[31moak\\033[0m\\n'; exec sleep 60");
    let tmux = json!({"socket": "mesa-default", "session": "mesa", "window": window});
    live.session("b7c8d9e0", json!({"tmux": tmux}));
    let read = |args: &[&str]| {
        let args = [&["scrollback", "b7c8d9e0", "--json"], args].concat();
        live.json(&args, &[])["data"].clone()
    };
    until("last line", || {
        read(&[])["text"]
            .as_str()
            .is_some_and(|text| text.contains("oak"))
    });
    let shown = read(&[]);
    let text = shown["text"].as_str().unwrap();
    assert!(
        text.starts_with("1\n2\n") && text.contains("\u{1b}[31moak"),
        "{text}"
    );
    assert_eq!(shown["mouse"], false);
    assert_eq!(read(&["--lines", "2", "--plain"])["text"], "300\noak");
}
