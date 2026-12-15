//! The app cases of `mesa automations` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn automations_add_boolean_json() {
    case(
        "automations-add-boolean-json",
        &["automations", "add", "true", "--json"],
        4,
    );
}

#[test]
fn automations_add_help() {
    case("automations-add-help", &["automations", "add", "--help"], 0);
}

#[test]
fn automations_add_json() {
    case(
        "automations-add-json",
        &["automations", "add", "x", "--json"],
        4,
    );
}

#[test]
fn automations_add_true_json() {
    case(
        "automations-add-true-json",
        &["automations", "add", "true", "--json"],
        4,
    );
}

#[test]
fn automations_add_word_text() {
    case(
        "automations-add-word-text",
        &["automations", "add", "refresh"],
        4,
    );
}

#[test]
fn automations_approve_help() {
    case(
        "automations-approve-help",
        &["automations", "approve", "--help"],
        0,
    );
}

#[test]
fn automations_approve_json() {
    case(
        "automations-approve-json",
        &["automations", "approve", "x", "--json"],
        2,
    );
}

#[test]
fn automations_approve_text() {
    case(
        "automations-approve-text",
        &["automations", "approve", "r1"],
        2,
    );
}

#[test]
fn automations_cancel_help() {
    case(
        "automations-cancel-help",
        &["automations", "cancel", "--help"],
        0,
    );
}

#[test]
fn automations_cancel_json() {
    case(
        "automations-cancel-json",
        &["automations", "cancel", "x", "--json"],
        3,
    );
}

#[test]
fn automations_disable_help() {
    case(
        "automations-disable-help",
        &["automations", "disable", "--help"],
        0,
    );
}

#[test]
fn automations_disable_json() {
    case(
        "automations-disable-json",
        &["automations", "disable", "x", "--json"],
        3,
    );
}

#[test]
fn automations_enable_help() {
    case(
        "automations-enable-help",
        &["automations", "enable", "--help"],
        0,
    );
}

#[test]
fn automations_enable_json() {
    case(
        "automations-enable-json",
        &["automations", "enable", "x", "--json"],
        3,
    );
}

#[test]
fn automations_enable_no_profile_json() {
    case(
        "automations-enable-no-profile-json",
        &["--profile", "work", "automations", "enable", "x", "--json"],
        3,
    );
}

#[test]
fn automations_enable_none_json() {
    case(
        "automations-enable-none-json",
        &["automations", "enable", "nightly", "--json"],
        3,
    );
}

#[test]
fn automations_install_help() {
    case(
        "automations-install-help",
        &["automations", "install", "--help"],
        0,
    );
}

#[test]
fn automations_install_json() {
    case(
        "automations-install-json",
        &["automations", "install", "--json"],
        0,
    );
}

#[test]
fn automations_list_help() {
    case(
        "automations-list-help",
        &["automations", "list", "--help"],
        0,
    );
}

#[test]
fn automations_list_json() {
    case(
        "automations-list-json",
        &["automations", "list", "--json"],
        0,
    );
}

#[test]
fn automations_list_no_profile_text() {
    case(
        "automations-list-no-profile-text",
        &["--profile", "work", "automations", "list"],
        3,
    );
}

#[test]
fn automations_list_text() {
    case("automations-list-text", &["automations", "list"], 0);
}

#[test]
fn automations_remove_help() {
    case(
        "automations-remove-help",
        &["automations", "remove", "--help"],
        0,
    );
}

#[test]
fn automations_remove_json() {
    case(
        "automations-remove-json",
        &["automations", "remove", "x", "--json"],
        3,
    );
}

#[test]
fn automations_remove_none_text() {
    case(
        "automations-remove-none-text",
        &["automations", "remove", "x"],
        3,
    );
}

#[test]
fn automations_status_help() {
    case(
        "automations-status-help",
        &["automations", "status", "--help"],
        0,
    );
}

#[test]
fn automations_status_json() {
    case(
        "automations-status-json",
        &["automations", "status", "--json"],
        0,
    );
}

#[test]
fn automations_status_text() {
    case("automations-status-text", &["automations", "status"], 0);
}

#[test]
fn automations_tick_help() {
    case(
        "automations-tick-help",
        &["automations", "tick", "--help"],
        0,
    );
}

#[test]
fn automations_tick_json() {
    case(
        "automations-tick-json",
        &["automations", "tick", "--json"],
        0,
    );
}

#[test]
fn automations_tick_text() {
    case("automations-tick-text", &["automations", "tick"], 0);
}

#[test]
fn automations_uninstall_help() {
    case(
        "automations-uninstall-help",
        &["automations", "uninstall", "--help"],
        0,
    );
}

#[test]
fn automations_uninstall_json() {
    case(
        "automations-uninstall-json",
        &["automations", "uninstall", "--json"],
        0,
    );
}

#[test]
fn automations_uninstall_text() {
    case(
        "automations-uninstall-text",
        &["automations", "uninstall"],
        0,
    );
}

#[test]
fn example_010_profile() {
    case(
        "example-010-profile",
        &[
            "--profile",
            "work",
            "automations",
            "add",
            "{name: refresh-docs, project: lantern-cove, when: cron, cron: \"*/2 * * * *\", run: refresh, notes: false, agent: claude, guardrail: ask}",
            "--json",
        ],
        3,
    );
}

#[test]
fn example_011_profile() {
    case(
        "example-011-profile",
        &["--profile", "work", "automations", "list", "--json"],
        3,
    );
}

#[test]
fn example_012_profile() {
    case(
        "example-012-profile",
        &[
            "--profile",
            "work",
            "automations",
            "disable",
            "refresh-docs",
            "--json",
        ],
        3,
    );
}

#[test]
fn example_013_profile() {
    case(
        "example-013-profile",
        &[
            "--profile",
            "work",
            "automations",
            "enable",
            "refresh-docs",
            "--json",
        ],
        3,
    );
}

#[test]
fn example_014_profile() {
    case(
        "example-014-profile",
        &[
            "--profile",
            "work",
            "automations",
            "remove",
            "refresh-docs",
            "--json",
        ],
        3,
    );
}

#[test]
fn example_015_profile() {
    case(
        "example-015-profile",
        &["--profile", "work", "automations", "install", "--json"],
        1,
    );
}

#[test]
fn example_016_profile() {
    case(
        "example-016-profile",
        &["--profile", "work", "automations", "status", "--json"],
        0,
    );
}

#[test]
fn example_017_profile() {
    case(
        "example-017-profile",
        &[
            "--profile",
            "work",
            "automations",
            "approve",
            "RUN_ID",
            "--json",
        ],
        1,
    );
}

#[test]
fn example_018_profile() {
    case(
        "example-018-profile",
        &[
            "--profile",
            "work",
            "automations",
            "cancel",
            "RUN_ID",
            "--json",
        ],
        1,
    );
}

#[test]
fn example_019_profile() {
    case(
        "example-019-profile",
        &["--profile", "work", "automations", "uninstall", "--json"],
        1,
    );
}
