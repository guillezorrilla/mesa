//! The app cases of `mesa obsidian` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn obsidian_manager_help() {
    case(
        "obsidian-manager-help",
        &["obsidian", "manager", "--help"],
        0,
    );
}

#[test]
fn obsidian_manager_json() {
    case(
        "obsidian-manager-json",
        &["obsidian", "manager", "--json"],
        1,
    );
}

#[test]
fn obsidian_manager_text() {
    case("obsidian-manager-text", &["obsidian", "manager"], 1);
}

#[test]
fn obsidian_vaults_help() {
    case("obsidian-vaults-help", &["obsidian", "vaults", "--help"], 0);
}

#[test]
fn obsidian_vaults_json() {
    case("obsidian-vaults-json", &["obsidian", "vaults", "--json"], 0);
}

#[test]
fn obsidian_vaults_text() {
    case("obsidian-vaults-text", &["obsidian", "vaults"], 0);
}
