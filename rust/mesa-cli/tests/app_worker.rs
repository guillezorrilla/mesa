//! The app cases of `mesa worker` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn example_007_worker() {
    case(
        "example-007-worker",
        &["worker", "my-app", "Add the CSV export"],
        2,
    );
}

#[test]
fn example_033_worker() {
    case(
        "example-033-worker",
        &[
            "worker",
            "lantern-cove",
            "Parse the tide tables into JSON; add tests",
        ],
        2,
    );
}

#[test]
fn example_034_worker() {
    case(
        "example-034-worker",
        &[
            "worker",
            "lantern-cove",
            "Draw the tide chart from the JSON shape in docs/tides.md",
        ],
        2,
    );
}

#[test]
fn example_035_worker() {
    case(
        "example-035-worker",
        &[
            "worker",
            "lantern-cove",
            "Rename tideTable to tideChart; fix the tests",
            "--model",
            "sonnet",
        ],
        2,
    );
}

#[test]
fn example_039_worker() {
    case(
        "example-039-worker",
        &["worker", "lantern-cove", "--task", "t-a1"],
        3,
    );
}

#[test]
fn worker_agent_json() {
    case(
        "worker-agent-json",
        &[
            "worker",
            "lantern-cove",
            "t",
            "--agent",
            "antigravity",
            "--json",
        ],
        2,
    );
}

#[test]
fn worker_help() {
    case("worker-help", &["worker", "--help"], 0);
}

#[test]
fn worker_json() {
    case("worker-json", &["worker", "lantern-cove", "--json"], 2);
}

#[test]
fn worker_no_goal_text() {
    case("worker-no-goal-text", &["worker", "lantern-cove"], 2);
}

#[test]
fn worker_outside_json() {
    case(
        "worker-outside-json",
        &["worker", "lantern-cove", "do a thing", "--json"],
        2,
    );
}

#[test]
fn worker_task_unknown_json() {
    case(
        "worker-task-unknown-json",
        &[
            "worker",
            "lantern-cove",
            "--task",
            "t-nope",
            "--parent",
            "b2c3d4e5",
            "--json",
        ],
        3,
    );
}
