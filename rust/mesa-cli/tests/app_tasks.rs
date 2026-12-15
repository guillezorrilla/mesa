//! The app cases of `mesa tasks` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_036_tasks() {
    case(
        "example-036-tasks",
        &[
            "tasks",
            "create",
            "Parse the tide tables into JSON; add tests",
            "--graph",
            "tides",
            "--json",
        ],
        0,
    );
}

#[test]
fn example_037_tasks() {
    case(
        "example-037-tasks",
        &[
            "tasks",
            "create",
            "Draw the tide chart from the JSON",
            "--graph",
            "tides",
            "--deps",
            "t-a1",
            "--json",
        ],
        3,
    );
}

#[test]
fn example_038_tasks() {
    case(
        "example-038-tasks",
        &["tasks", "--graph", "tides", "--ready", "--json"],
        0,
    );
}

#[test]
fn tasks_cancel_help() {
    case("tasks-cancel-help", &["tasks", "cancel", "--help"], 0);
}

#[test]
fn tasks_cancel_json() {
    case("tasks-cancel-json", &["tasks", "cancel", "x", "--json"], 3);
}

#[test]
fn tasks_cancel_unknown_text() {
    case(
        "tasks-cancel-unknown-text",
        &["tasks", "cancel", "t-nope"],
        3,
    );
}

#[test]
fn tasks_coordinator_json() {
    case(
        "tasks-coordinator-json",
        &["tasks", "--coordinator", "a1b2c3d4", "--json"],
        0,
    );
}

#[test]
fn tasks_create_bad_graph_json() {
    case(
        "tasks-create-bad-graph-json",
        &["tasks", "create", "x", "--graph", "bad graph", "--json"],
        2,
    );
}

#[test]
fn tasks_create_blank_json() {
    case(
        "tasks-create-blank-json",
        &["tasks", "create", "  ", "--json"],
        2,
    );
}

#[test]
fn tasks_create_coordinator_json() {
    case(
        "tasks-create-coordinator-json",
        &[
            "tasks",
            "create",
            "x",
            "--coordinator",
            "abc12345",
            "--json",
        ],
        3,
    );
}

#[test]
fn tasks_create_deps_json() {
    case(
        "tasks-create-deps-json",
        &[
            "tasks",
            "create",
            "Label the axes",
            "--graph",
            "tides",
            "--deps",
            "t-tide0001, t-tide0002",
            "--json",
        ],
        0,
    );
}

#[test]
fn tasks_create_help() {
    case("tasks-create-help", &["tasks", "create", "--help"], 0);
}

#[test]
fn tasks_create_json() {
    case("tasks-create-json", &["tasks", "create", "x", "--json"], 0);
}

#[test]
fn tasks_create_text() {
    case(
        "tasks-create-text",
        &["tasks", "create", "Chart the tides", "--deps", "t-tide0001"],
        0,
    );
}

#[test]
fn tasks_create_unknown_deps_json() {
    case(
        "tasks-create-unknown-deps-json",
        &["tasks", "create", "x", "--deps", "t-nope,t-gone", "--json"],
        3,
    );
}

#[test]
fn tasks_graphs_json() {
    case("tasks-graphs-json", &["tasks", "--json"], 0);
}

#[test]
fn tasks_graphs_text() {
    case("tasks-graphs-text", &["tasks"], 0);
}

#[test]
fn tasks_help() {
    case("tasks-help", &["tasks", "--help"], 0);
}

#[test]
fn tasks_json() {
    case("tasks-json", &["tasks", "--json"], 0);
}

#[test]
fn tasks_retry_help() {
    case("tasks-retry-help", &["tasks", "retry", "--help"], 0);
}

#[test]
fn tasks_retry_json() {
    case("tasks-retry-json", &["tasks", "retry", "x", "--json"], 3);
}

#[test]
fn tasks_retry_unknown_json() {
    case(
        "tasks-retry-unknown-json",
        &["tasks", "retry", "t-nope", "--json"],
        3,
    );
}

#[test]
fn tasks_show_blocked_json() {
    case(
        "tasks-show-blocked-json",
        &["tasks", "show", "t-tide0004", "--json"],
        0,
    );
}

#[test]
fn tasks_show_blocked_text() {
    case(
        "tasks-show-blocked-text",
        &["tasks", "show", "t-tide0004"],
        0,
    );
}

#[test]
fn tasks_show_failed_text() {
    case(
        "tasks-show-failed-text",
        &["tasks", "show", "t-tide0005"],
        0,
    );
}

#[test]
fn tasks_show_help() {
    case("tasks-show-help", &["tasks", "show", "--help"], 0);
}

#[test]
fn tasks_show_json() {
    case("tasks-show-json", &["tasks", "show", "x", "--json"], 3);
}

#[test]
fn tasks_show_pending_text() {
    case(
        "tasks-show-pending-text",
        &["tasks", "show", "t-tide0003"],
        0,
    );
}

#[test]
fn tasks_show_succeeded_json() {
    case(
        "tasks-show-succeeded-json",
        &["tasks", "show", "t-tide0001", "--json"],
        0,
    );
}

#[test]
fn tasks_create_spec_file_missing_json() {
    case(
        "tasks-create-spec-file-missing-json",
        &[
            "tasks",
            "create",
            "--spec-file",
            "/nonexistent/spec.md",
            "--json",
        ],
        2,
    );
}

// #1447: inside a Mesa window `mesa tasks` lists the caller's open tasks as short rows; --all
// adds settled and other coordinators' tasks, --full gives every field, and outside a window
// nothing changes.
#[test]
fn tasks_in_a_window_are_the_callers_open_ones_in_short() {
    let live = common::Live::new();
    let window = [("MESA_SESSION_ID", "a1b2c3d4")];
    let ids = |v: &serde_json::Value| -> Vec<String> {
        v["data"]["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let mine = live.json(&["tasks", "--json"], &window);
    assert_eq!(ids(&mine), ["t-tide0002", "t-tide0004"], "{mine}");
    let keys: Vec<&str> = mine["data"]["tasks"][0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["id", "graph", "state", "deps", "worker", "spec"]);
    let charts = live.json(&["tasks", "--graph", "charts", "--json"], &window);
    assert_eq!(ids(&charts), ["t-tide0004"]);
    let all = live.json(&["tasks", "--all", "--json"], &window);
    assert_eq!(ids(&all).len(), 5);
    assert_eq!(
        all["data"]["tasks"][0]["spec"],
        "Parse the tide tables into JSON"
    );
    let full = live.json(&["tasks", "--full", "--json"], &window);
    let outside = live.json(&["tasks", "--json"], &[]);
    assert_eq!(full, outside);
    assert_eq!(
        outside["data"]["tasks"][0]["spec"],
        "Parse the tide tables into JSON\nWith tests."
    );
}
