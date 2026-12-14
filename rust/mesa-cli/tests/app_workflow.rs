//! The app cases of `mesa workflow` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn workflow_help() {
    case("workflow-help", &["workflow", "--help"], 0);
}

#[test]
fn workflow_json() {
    case("workflow-json", &["workflow", "b2c3d4e5", "x", "--json"], 2);
}

#[test]
fn workflow_text() {
    case("workflow-text", &["workflow", "b2c3d4e5", "doing"], 2);
}
