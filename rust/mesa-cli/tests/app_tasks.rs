//! The app cases of `mesa tasks` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn criteria_follow_the_tested_revision() {
    use common::{Live, bots, machine_moves::git};
    use serde_json::{Value, json};

    crate::app_bot_advisor::held_evidence_survives_a_follow_up();
    let live = Live::new();
    live.tool("claude", bots::CLAUDE);
    live.session("aaaaaaaa", json!({}));
    let run = |args: &[&str]| live.json(&[&["--json"], args].concat(), &[])["data"].clone();
    let mut criteria = json!([
        {"text":"Reject empty readings", "required":true},
        {"text":"Keep noon labels", "required":true, "kind":"review"},
        {"text":"Help updated"}
    ]);
    // More than the terminal command limit if the goal inlines every criterion.
    for _ in 0..25 {
        criteria
            .as_array_mut()
            .unwrap()
            .push(json!({"text":"x".repeat(500)}));
    }
    let task = run(&[
        "tasks",
        "create",
        "Tide chart",
        "--criteria",
        &criteria.to_string(),
    ]);
    let id = task["id"].as_str().unwrap().to_owned();
    let dep = run(&["tasks", "create", "Publish", "--deps", &id]);
    let last = run(&[
        "tasks",
        "create",
        "Announce",
        "--deps",
        dep["id"].as_str().unwrap(),
    ]);
    let legacy = run(&["tasks", "create", "Update help"]);
    assert!(legacy.get("criteria").is_none());
    let show = |t: &Value| run(&["tasks", "show", t["id"].as_str().unwrap()]);
    let pending = || assert_eq!(show(&dep)["heldBy"], id);
    let started = run(&[
        "worker",
        "lantern-cove",
        "--task",
        &id,
        "--parent",
        "aaaaaaaa",
        "--view",
        "terminal",
    ]);
    let worker_id = started["worker"].as_str().unwrap();
    let worker = &bots::inside(worker_id);
    let record = bots::record(&live, worker_id);
    assert!(
        record["goal"]
            .as_str()
            .unwrap()
            .contains(&format!("tasks show {id}"))
    );
    let project = std::path::PathBuf::from(record["worktree"]["path"].as_str().unwrap());
    let commit = || {
        git(&project, &["commit", "--allow-empty", "-m", "Chart"]);
        git(&project, &["rev-parse", "HEAD"]).trim().to_owned()
    };
    live.write(".config/git/ignore", "checks.txt\nchart.log\n");
    let first = commit();
    std::fs::write(
        project.join("checks.txt"),
        "Empty input rejected. Noon labels remain.",
    )
    .unwrap();
    live.write("chart.png", "image");
    let evidence = |n: u8, rev: &str, outcome: &str| {
        json!({
            "criterion": n, "result": outcome, "revision": rev, "source": project.join("checks.txt"),
            "assertion": if n == 1 { "Empty input rejected" } else { "Noon labels remain" }
        })
    };
    let pass = |n, rev: &str| evidence(n, rev, "passed");
    let add = |rows: Value| run(&["tasks", "evidence", &id, &rows.to_string()]);
    let refuse = |row: Value, env: &[(&str, &str)]| {
        let said = live.said(
            &[
                "tasks",
                "evidence",
                &id,
                &json!([row]).to_string(),
                "--json",
            ],
            "",
            env,
        );
        assert_eq!(said["error"]["code"], "usage", "{said}");
    };
    let mut outside = pass(1, &first);
    outside["source"] = json!(live.home.join("chart.png"));
    refuse(outside, worker);
    // A follow-up can be queued before this worker reports on its current criteria.
    let mut queued = record.clone();
    queued["task"] = json!("t-follow");
    live.session(worker_id, queued);
    live.json(
        &[
            "report",
            "done",
            "Chart complete",
            "--evidence",
            &json!([pass(1, &first), pass(3, &first)]).to_string(),
            "--json",
        ],
        worker,
    );
    // Simulate a delayed sign-off by holding the report while a newer check arrives.
    let ledger = live.home.join(".mesa/default/reports.json");
    let held = live.home.join("held.json");
    std::fs::rename(&ledger, &held).unwrap();
    add(json!([evidence(3, &first, "failed")]));
    std::fs::rename(&held, &ledger).unwrap();
    let correction = live.said(
        &[
            "report",
            "done",
            "Correction",
            "--evidence",
            &json!([evidence(1, &first, "failed")]).to_string(),
            "--json",
        ],
        "",
        worker,
    );
    assert_eq!(correction["error"]["code"], "usage");
    // A follow-up reports before the parent next looks at the task.
    live.json(&["report", "failed", "Follow-up failed", "--json"], worker);
    let shown = show(&task);
    assert_eq!(shown["criteria"][2]["status"], "failed");
    assert_eq!(shown["criteria"][3]["status"], "unchecked");
    assert_eq!(shown["state"], "succeeded");
    assert_eq!(shown["criteria"][0]["status"], "passed");
    assert_eq!(shown["criteria"][1]["status"], "unchecked");
    pending();
    assert_eq!(
        run(&["tasks", "create", "Also waits", "--deps", &id])["state"],
        "pending"
    );
    assert_eq!(show(&legacy)["state"], "ready");
    refuse(pass(2, &first), worker);
    let mut screenshot = pass(2, &first);
    screenshot["source"] = json!(live.home.join("chart.png"));
    for empty in [
        " ",
        "\u{200b}",
        "\u{001b}",
        "\u{3164}",
        "\u{2800}",
        "\u{1b}[0m",
    ] {
        screenshot["assertion"] = json!(empty);
        refuse(screenshot.clone(), &[]);
    }
    refuse(pass(2, &"f".repeat(40)), &[]);
    let mut missing = pass(1, &first);
    missing["source"] = json!(project.join("missing/../checks.txt"));
    refuse(missing, &[]);
    let mut trailing = pass(1, &first);
    trailing["source"] = json!(project.join("checks.txt "));
    refuse(trailing, &[]);
    let mut large = pass(1, &first);
    let log = live.home.join("large.log");
    std::fs::File::create(&log)
        .unwrap()
        .set_len(8 * 1024 * 1024 + 1)
        .unwrap();
    large["source"] = json!(log);
    refuse(large, &[]);
    assert_eq!(
        add(json!([evidence(2, &first, "failed")]))["criteria"][1]["status"],
        "failed"
    );
    pending();
    let reviewer = &[("MESA_SESSION_ID", "cccccccc")];
    live.session(
        "cccccccc",
        json!({"cwd":project,"review":{"pr":11,"round":1,"mode":"drafts","head":first}}),
    );
    let review = live.json(
        &[
            "tasks",
            "evidence",
            &id,
            &json!([pass(2, &first)]).to_string(),
            "--json",
        ],
        reviewer,
    )["data"]
        .clone();
    assert_eq!(review["criteria"][1]["evidence"]["revision"], first);
    assert_eq!(review["criteria"][1]["evidence"]["by"], "cccccccc");
    assert_eq!(show(&dep)["state"], "ready");
    std::fs::write(project.join("checks.txt"), "Changed results").unwrap();
    pending();
    std::fs::remove_file(project.join("checks.txt")).unwrap();
    assert_eq!(show(&task)["criteria"][0]["status"], "stale");
    refuse(pass(1, &first), &[]);
    live.write("outside.txt", "Empty input rejected. Noon labels remain.");
    std::os::unix::fs::symlink(live.home.join("outside.txt"), project.join("checks.txt")).unwrap();
    pending();
    refuse(pass(1, &first), worker);
    std::fs::remove_file(project.join("checks.txt")).unwrap();
    std::fs::write(
        project.join("checks.txt"),
        "Empty input rejected. Noon labels remain.",
    )
    .unwrap();
    assert_eq!(show(&dep)["state"], "ready");
    let next = commit();
    assert_eq!(show(&last)["dependencies"][0]["state"], "pending");
    let refused = live.said(
        &[
            "worker",
            "lantern-cove",
            "--task",
            dep["id"].as_str().unwrap(),
            "--json",
        ],
        "",
        &[],
    );
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("pending"),
        "{refused}"
    );
    assert_eq!(show(&task)["criteria"][1]["status"], "stale");
    pending();
    refuse(pass(2, &next), reviewer);
    add(json!([pass(1, &next), pass(2, &next)]));
    assert_eq!(show(&dep)["state"], "ready");
    let other = live.home.join("other");
    git(
        &project,
        &["clone", "--quiet", ".", other.to_str().unwrap()],
    );
    std::fs::write(project.join("chart.log"), "local output").unwrap();
    assert_eq!(show(&dep)["state"], "ready");
    std::fs::write(project.join("untracked"), "dirty").unwrap();
    let env = [
        ("GIT_DIR", other.join(".git")),
        ("GIT_WORK_TREE", other.clone()),
    ];
    let foreign = env
        .each_ref()
        .map(|(key, path)| (*key, path.to_str().unwrap()));
    refuse(pass(1, &next), &foreign);
    assert_eq!(
        live.json(&["tasks", "show", &id, "--json"], &foreign)["data"]["criteria"][0]["status"],
        "stale"
    );
    pending();
    std::fs::rename(&project, live.home.join("gone")).unwrap();
    pending();
    assert_eq!(show(&legacy)["state"], "ready");
}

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
