//! The app cases of `mesa hooks` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn hooks_install_help() {
    case("hooks-install-help", &["hooks", "install", "--help"], 0);
}

#[test]
fn hooks_install_json() {
    case("hooks-install-json", &["hooks", "install", "--json"], 0);
}

#[test]
fn hooks_status_help() {
    case("hooks-status-help", &["hooks", "status", "--help"], 0);
}

#[test]
fn hooks_status_json() {
    case("hooks-status-json", &["hooks", "status", "--json"], 0);
}

#[test]
fn hooks_status_text() {
    case("hooks-status-text", &["hooks", "status"], 0);
}

#[test]
fn hooks_uninstall_help() {
    case("hooks-uninstall-help", &["hooks", "uninstall", "--help"], 0);
}

#[test]
fn hooks_uninstall_json() {
    case("hooks-uninstall-json", &["hooks", "uninstall", "--json"], 0);
}

#[test]
fn hooks_uninstall_text() {
    case("hooks-uninstall-text", &["hooks", "uninstall"], 0);
}
