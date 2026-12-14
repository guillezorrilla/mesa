//! The app cases of `mesa sessions` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_006_sessions() {
    case("example-006-sessions", &["sessions"], 0);
}

#[test]
fn example_024_sessions() {
    case("example-024-sessions", &["sessions", "--json"], 0);
}

#[test]
fn example_028_sessions() {
    case("example-028-sessions", &["sessions", "--tree"], 0);
}

#[test]
fn example_029_sessions() {
    case(
        "example-029-sessions",
        &["sessions", "b2c3d4e5", "--children", "--json"],
        3,
    );
}

#[test]
fn sessions_all_archived_json() {
    case(
        "sessions-all-archived-json",
        &["sessions", "--all", "--archived", "--json"],
        2,
    );
}

#[test]
fn sessions_archived_text() {
    case("sessions-archived-text", &["sessions", "--archived"], 0);
}

#[test]
fn sessions_children_json() {
    case(
        "sessions-children-json",
        &["sessions", "--children", "--json"],
        2,
    );
}

#[test]
fn sessions_children_tree() {
    case(
        "sessions-children-tree",
        &["sessions", "b2c3d4e5", "--children", "--tree"],
        2,
    );
}

#[test]
fn sessions_config_help() {
    case("sessions-config-help", &["sessions", "config", "--help"], 0);
}

#[test]
fn sessions_config_json() {
    case(
        "sessions-config-json",
        &["sessions", "config", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn sessions_controls_bad_id_json() {
    case(
        "sessions-controls-bad-id-json",
        &["sessions", "controls", "NOT-AN-ID", "--json"],
        3,
    );
}

#[test]
fn sessions_controls_help() {
    case(
        "sessions-controls-help",
        &["sessions", "controls", "--help"],
        0,
    );
}

#[test]
fn sessions_controls_json() {
    case(
        "sessions-controls-json",
        &["sessions", "controls", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn sessions_help() {
    case("sessions-help", &["sessions", "--help"], 0);
}

#[test]
fn sessions_id_json() {
    case("sessions-id-json", &["sessions", "b2c3d4e5", "--json"], 2);
}

#[test]
fn sessions_mode_help() {
    case("sessions-mode-help", &["sessions", "mode", "--help"], 0);
}

#[test]
fn sessions_mode_json() {
    case(
        "sessions-mode-json",
        &["sessions", "mode", "b2c3d4e5", "x", "--json"],
        3,
    );
}

#[test]
fn sessions_model_help() {
    case("sessions-model-help", &["sessions", "model", "--help"], 0);
}

#[test]
fn sessions_model_json() {
    case(
        "sessions-model-json",
        &["sessions", "model", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn sessions_tree_json() {
    case("sessions-tree-json", &["sessions", "--tree", "--json"], 0);
}

#[test]
fn sessions_view_help() {
    case("sessions-view-help", &["sessions", "view", "--help"], 0);
}

#[test]
fn sessions_view_json() {
    case(
        "sessions-view-json",
        &["sessions", "view", "b2c3d4e5", "x", "--json"],
        2,
    );
}

#[test]
fn sessions_view_text() {
    case(
        "sessions-view-text",
        &["sessions", "view", "b2c3d4e5", "grid"],
        2,
    );
}
