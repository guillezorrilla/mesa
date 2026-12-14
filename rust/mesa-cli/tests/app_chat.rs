//! The app cases of `mesa chat` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn chat_count_zero_json() {
    case(
        "chat-count-zero-json",
        &["chat", "zzzz9999", "--count", "0", "--json"],
        2,
    );
}

#[test]
fn chat_unknown_text() {
    case("chat-unknown-text", &["chat", "zzzz9999"], 3);
}

#[test]
fn example_032_chat() {
    case("example-032-chat", &["chat", "b2c3d4e5", "--count", "5"], 3);
}
