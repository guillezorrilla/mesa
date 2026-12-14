//! The app cases of `mesa image` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn image_preview_help() {
    case("image-preview-help", &["image", "preview", "--help"], 0);
}

#[test]
fn image_preview_json() {
    case(
        "image-preview-json",
        &["image", "preview", "b2c3d4e5", "README.md", "--json"],
        3,
    );
}

#[test]
fn image_send_help() {
    case("image-send-help", &["image", "send", "--help"], 0);
}

#[test]
fn image_send_json() {
    case(
        "image-send-json",
        &[
            "image",
            "send",
            "b2c3d4e5",
            "README.md",
            "--revision",
            "x",
            "--profile",
            "x",
            "--json",
        ],
        3,
    );
}
