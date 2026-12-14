//! The app cases of `mesa config` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn config_help() {
    case("config-help", &["config", "--help"], 0);
}

#[test]
fn config_json() {
    case("config-json", &["config", "--json"], 0);
}

#[test]
fn config_no_profile_json() {
    case(
        "config-no-profile-json",
        &["--profile", "work", "config", "--json"],
        3,
    );
}

#[test]
fn config_no_profile_text() {
    case(
        "config-no-profile-text",
        &["--profile", "work", "config"],
        3,
    );
}

#[test]
fn config_set_alias_json() {
    case(
        "config-set-alias-json",
        &["config", "set", "vault.capture", "off", "--json"],
        0,
    );
}

#[test]
fn config_set_board_json() {
    case(
        "config-set-board-json",
        &["config", "set", "board.columns", "3", "--json"],
        4,
    );
}

#[test]
fn config_set_font_json() {
    case(
        "config-set-font-json",
        &["config", "set", "terminal.fontFamily", "Menlo", "--json"],
        0,
    );
}

#[test]
fn config_set_help() {
    case("config-set-help", &["config", "set", "--help"], 0);
}

#[test]
fn config_set_json() {
    case(
        "config-set-json",
        &["config", "set", "README.md", "x", "--json"],
        4,
    );
}

#[test]
fn config_set_key_json() {
    case(
        "config-set-key-json",
        &["config", "set", "keys.tide-key", "abc", "--json"],
        0,
    );
}

#[test]
fn config_set_list_json() {
    case(
        "config-set-list-json",
        &[
            "config",
            "set",
            "logs.recentProjects",
            "[tide-1, tide-2]",
            "--json",
        ],
        0,
    );
}

#[test]
fn config_set_model_json() {
    case(
        "config-set-model-json",
        &["config", "set", "decisions.model", "jev", "--json"],
        2,
    );
}

#[test]
fn config_set_no_profile_json() {
    case(
        "config-set-no-profile-json",
        &[
            "--profile",
            "work",
            "config",
            "set",
            "decisions.threshold",
            "1",
            "--json",
        ],
        3,
    );
}

#[test]
fn config_set_text() {
    case(
        "config-set-text",
        &["config", "set", "appearance.theme", "dark"],
        0,
    );
}

#[test]
fn config_set_threshold_json() {
    case(
        "config-set-threshold-json",
        &["config", "set", "decisions.threshold", "0.6", "--json"],
        0,
    );
}
