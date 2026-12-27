//! The app cases of `mesa worker` (tests/cases), each run by tests/common.

use crate::common;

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

// --full is a flag of its own: it parses, and a start's refusals come as without it.
#[test]
fn worker_full_json() {
    case(
        "worker-full-json",
        &["worker", "lantern-cove", "--full", "--json"],
        2,
    );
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

#[test]
fn worker_follow_unknown_json() {
    case(
        "worker-follow-unknown-json",
        &[
            "worker",
            "--follow",
            "zzzzzzzz",
            "--json",
            "--",
            "Fix the tide test",
        ],
        3,
    );
}

#[test]
fn worker_interrupt_alone_json() {
    case(
        "worker-interrupt-alone-json",
        &["worker", "lantern-cove", "x", "--interrupt", "--json"],
        2,
    );
}

#[test]
fn worker_modes_json() {
    case(
        "worker-modes-json",
        &["worker", "--follow", "a1b2c3d4", "--ready", "--json"],
        2,
    );
}

#[test]
fn worker_ready_outside_json() {
    case(
        "worker-ready-outside-json",
        &["worker", "lantern-cove", "--ready", "--json"],
        2,
    );
}

#[test]
fn worker_task_file_missing_json() {
    case(
        "worker-task-file-missing-json",
        &[
            "worker",
            "lantern-cove",
            "--task-file",
            "/nonexistent/spec.md",
            "--json",
        ],
        2,
    );
}

#[test]
fn children_default_to_their_parents_agent() {
    let live = common::Live::new();
    live.tool("codex", "echo 'codex-cli 0.179.0'\n");
    live.tool("agy", "echo 1.6.4\n");
    live.tool("claude", common::bots::CLAUDE);
    let parent = "ab12cd34";
    let inside = common::bots::inside(parent);
    live.session(parent, serde_json::json!({"agent": "codex"}));
    let worker = ["worker", "lantern-cove", "count the boats", "--json"];
    assert_eq!(live.json(&worker, &inside)["data"]["agent"], "codex");

    live.session(parent, serde_json::json!({"agent": "antigravity"}));
    let open = ["open", "lantern-cove", "--parent", parent, "--json"];
    assert_eq!(live.json(&open, &[])["data"]["agent"], "antigravity");
    let explicit = [&open[..], &["--agent", "claude"]].concat();
    assert_eq!(live.json(&explicit, &[])["data"]["agent"], "claude");
    let root = ["open", "lantern-cove", "--no-parent", "--json"];
    assert_eq!(live.json(&root, &inside)["data"]["agent"], "claude");
}
