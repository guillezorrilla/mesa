//! The app cases of `mesa prompts` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn prompts_help() {
    case("prompts-help", &["prompts", "--help"], 0);
}

#[test]
fn prompts_json() {
    case("prompts-json", &["prompts", "--json"], 0);
}

#[test]
fn prompts_remove_help() {
    case("prompts-remove-help", &["prompts", "remove", "--help"], 0);
}

#[test]
fn prompts_remove_json() {
    case(
        "prompts-remove-json",
        &["prompts", "remove", "x", "--json"],
        3,
    );
}

#[test]
fn prompts_remove_none_text() {
    case("prompts-remove-none-text", &["prompts", "remove", "x"], 3);
}

#[test]
fn prompts_save_accented_json() {
    case(
        "prompts-save-accented-json",
        &["prompts", "save", "Révision", "x", "--json"],
        0,
    );
}

#[test]
fn prompts_save_empty_json() {
    case(
        "prompts-save-empty-json",
        &["prompts", "save", "x", "", "--json"],
        4,
    );
}

#[test]
fn prompts_save_help() {
    case("prompts-save-help", &["prompts", "save", "--help"], 0);
}

#[test]
fn prompts_save_json() {
    case(
        "prompts-save-json",
        &["prompts", "save", "x", "hello", "--json"],
        0,
    );
}

#[test]
fn prompts_save_text() {
    case(
        "prompts-save-text",
        &["prompts", "save", "Review", "Review the current change"],
        0,
    );
}

#[test]
fn prompts_save_trimmed_json() {
    case(
        "prompts-save-trimmed-json",
        &["prompts", "save", "  Review  ", "Look again", "--json"],
        0,
    );
}

#[test]
fn prompts_text() {
    case("prompts-text", &["prompts"], 0);
}
