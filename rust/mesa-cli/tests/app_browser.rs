//! The app cases of `mesa browser` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn browser_annotate_preview_help() {
    case(
        "browser-annotate-preview-help",
        &["browser", "annotate-preview", "--help"],
        0,
    );
}

#[test]
fn browser_annotate_preview_json() {
    case(
        "browser-annotate-preview-json",
        &[
            "browser",
            "annotate-preview",
            "b2c3d4e5",
            "--url",
            "x",
            "--title",
            "x",
            "--selector",
            "x",
            "--text",
            "x",
            "--comment",
            "x",
            "--selection-profile",
            "x",
            "--json",
        ],
        3,
    );
}

#[test]
fn browser_annotate_preview_required() {
    case(
        "browser-annotate-preview-required",
        &["browser", "annotate-preview", "b2c3d4e5", "--url", "x"],
        2,
    );
}

#[test]
fn browser_annotate_send_help() {
    case(
        "browser-annotate-send-help",
        &["browser", "annotate-send", "--help"],
        0,
    );
}

#[test]
fn browser_annotate_send_json() {
    case(
        "browser-annotate-send-json",
        &[
            "browser",
            "annotate-send",
            "b2c3d4e5",
            "--url",
            "x",
            "--title",
            "x",
            "--selector",
            "x",
            "--text",
            "x",
            "--comment",
            "x",
            "--selection-profile",
            "x",
            "--source",
            "x",
            "--revision",
            "x",
            "--json",
        ],
        3,
    );
}

#[test]
fn browser_clear_help() {
    case("browser-clear-help", &["browser", "clear", "--help"], 0);
}

#[test]
fn browser_clear_json() {
    case(
        "browser-clear-json",
        &["browser", "clear", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn browser_clear_unknown_text() {
    case(
        "browser-clear-unknown-text",
        &["browser", "clear", "zzzz9999"],
        3,
    );
}

#[test]
fn browser_external_help() {
    case(
        "browser-external-help",
        &["browser", "external", "--help"],
        0,
    );
}

#[test]
fn browser_external_json() {
    case(
        "browser-external-json",
        &["browser", "external", "x", "--json"],
        2,
    );
}

#[test]
fn browser_external_text() {
    case(
        "browser-external-text",
        &["browser", "external", "localhost"],
        2,
    );
}

#[test]
fn browser_select_help() {
    case("browser-select-help", &["browser", "select", "--help"], 0);
}

#[test]
fn browser_select_json() {
    case(
        "browser-select-json",
        &[
            "browser",
            "select",
            "b2c3d4e5",
            "--url",
            "x",
            "--title",
            "x",
            "--selector",
            "x",
            "--text",
            "x",
            "--selection-profile",
            "x",
            "--owner-pid",
            "x",
            "--owner-socket",
            "x",
            "--json",
        ],
        3,
    );
}
