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
    let original = started["worker"].as_str().unwrap();
    let pointer = format!("tasks show {id}");
    assert!(
        bots::record(&live, original)["goal"]
            .as_str()
            .unwrap()
            .contains(&pointer)
    );
    live.write("next.md", "Finish the chart.");
    let note = live.home.join("next.md");
    let successor = run(&["handoff", original, "--note", note.to_str().unwrap()]);
    let worker_id = successor["to"].as_str().unwrap();
    let worker = &bots::inside(worker_id);
    let record = bots::record(&live, worker_id);
    assert!(record["goal"].as_str().unwrap().contains(&pointer));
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
    queued["pinContext"] = json!("private");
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
    assert!(!shown.to_string().contains("Chart complete"));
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

#[test]
fn a_successor_lists_and_starts_the_tasks_it_goes_on_with() {
    use common::bots::inside;
    use serde_json::json;

    let live = common::Live::new();
    live.tool(
        "claude",
        "case \"$1\" in --version) echo '2.1.400 (Claude Code)' ;; *) exec cat ;; esac",
    );
    let (planner, successor) = ("dd33ff44", "ab12cd34");
    live.session(planner, json!({}));
    let made = live.json(
        &["tasks", "create", "Chart the bay", "--json"],
        &inside(planner),
    );
    live.session(planner, json!({"endedAt": "2026-01-01T10:05:00.000Z"}));
    live.session(
        successor,
        json!({"parent": planner, "handoffFrom": planner}),
    );
    let listed = live.json(&["tasks", "--json"], &inside(successor));
    assert_eq!(
        listed["data"]["tasks"][0]["id"], made["data"]["id"],
        "{listed}"
    );
    let id = made["data"]["id"].as_str().unwrap();
    live.json(&["tasks", "pins", id, "--json"], &inside(successor));
    let started = live.json(
        &["worker", "lantern-cove", "--ready", "--json"],
        &inside(successor),
    );
    assert_eq!(
        started["data"]["started"][0]["task"], made["data"]["id"],
        "{started}"
    );
    assert!(
        started["data"]["started"][0]["worker"].is_string(),
        "{started}"
    );
}

#[test]
fn pins_follow_authorized_successors() {
    use common::bots::{inside, refused};
    use serde_json::{Value, json};

    let live = common::Live::new();
    live.tool(
        "claude",
        "case \"$1\" in --version) echo '2.1.400 (Claude Code)' ;; *) exec cat ;; esac",
    );
    live.tool(
        "codex",
        "case \"$1\" in --version) echo 'codex-cli 0.179.0' ;; *) exec cat ;; esac",
    );
    let parent = "ab12cd34";
    let prior = "dd33ff44";
    live.session(prior, json!({"agentSessionId":"original","resumedBy":parent,"endedAt":"2026-01-01T10:05:00.000Z"}));
    live.session(
        parent,
        json!({"agentSessionId":"original","resumedFrom":prior}),
    );
    let plan = || {
        live.json(
            &["tasks", "create", "Chart the bay", "--json"],
            &inside(parent),
        )["data"]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let start = |id: &str, project: &str| {
        live.json(
            &["worker", project, "--task", id, "--json"],
            &inside(parent),
        )["data"]["worker"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let record = |id: &str| -> Value {
        serde_json::from_str(&live.read(&format!(".mesa/default/sessions/{id}.json"))).unwrap()
    };
    let hook = |id: &str, source: &str| {
        let worker = record(id);
        let event = json!({"hook_event_name":"SessionStart", "source":source,
            "session_id":worker["agentSessionId"].as_str().unwrap_or(id)});
        let (status, out, err) = live.run(
            &["hook", worker["agent"].as_str().unwrap()],
            &event.to_string(),
            &inside(id),
        );
        assert_eq!(status, Some(0), "{err}");
        out
    };
    live.write("next.md", "Finish the chart.");
    let handoff = |id: &str| {
        let note = live.home.join("next.md");
        live.json(
            &[
                "handoff",
                id,
                "--note",
                note.to_str().unwrap(),
                "--agent",
                "codex",
                "--json",
            ],
            &[],
        )["data"]["to"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let units = "wiki/decisions/units.md";
    let chart = "wiki/decisions/chart.md";
    let write = |path: &str, rule: &str, fields: &str| {
        live.write(
            &format!("vault/{path}"),
            &format!(
                "---\ntype: decision\nproject: lantern-cove\n{fields}---\n# Chart\n\n{rule}\n"
            ),
        )
    };
    write(units, "Use fathoms", "");
    write(chart, "Plot reefs", "");

    let baseline = start(&plan(), "lantern-cove");
    for words in [
        hook(&baseline, "startup"),
        hook(&handoff(&baseline), "startup"),
    ] {
        assert!(!words.contains("Use fathoms") && !words.contains("Plot reefs"));
    }

    let task = plan();
    let pins = |flags: &[&str]| {
        live.json(
            &[&["tasks", "pins", &task, "--json"][..], flags].concat(),
            &inside(parent),
        )["data"]
            .clone()
    };
    live.write(
        "vault/wiki/decisions/other.md",
        "---\ntype: note\nproject: lantern-cove\n---\nOther",
    );
    let choices = live.json(&["tasks", "pins", &task, "--json"], &[]);
    assert_eq!(choices["data"]["choices"], json!([chart, units]));
    assert!(record(parent)["pinContext"].is_null());
    refused(
        &live,
        &["tasks", "pins", &task, "--pin", "wiki/decisions/Units.md"],
        &inside(parent),
    );
    pins(&["--pin", units]);
    assert!(
        refused(&live, &["share", prior, "--out", "copy"], &[])
            .1
            .contains("private")
    );
    assert!(
        refused(&live, &["share", parent, "--out", "copy"], &[])
            .1
            .contains("private")
    );
    pins(&["--pin", units]);
    let pinned = pins(&["--pin", chart]);
    assert_eq!(pinned["pins"].as_array().unwrap().len(), 2);
    assert_eq!(pinned["pins"][0]["text"], "Use fathoms");
    let lower = live.home.join("vault").join(units);
    let upper = lower.with_file_name("Units.md");
    std::fs::rename(&lower, &upper).unwrap();
    assert!(pins(&[])["pins"][0]["warning"].is_string());
    std::fs::rename(&upper, &lower).unwrap();
    assert!(
        !live
            .read(".mesa/default/tasks.json")
            .contains("Use fathoms")
    );
    let worker = start(&task, "lantern-cove");
    let log = live
        .home
        .join(format!(".mesa/default/sessions/events/{worker}.jsonl"));
    std::fs::create_dir_all(&log).unwrap();
    let event = json!({"hook_event_name":"SessionStart","source":"startup","session_id":record(&worker)["agentSessionId"]});
    let (status, _, _) = live.run(&["hook", "claude"], &event.to_string(), &inside(&worker));
    assert_ne!(status, Some(0));
    assert!(record(&worker)["pinContext"].is_null());
    std::fs::remove_dir(log).unwrap();
    let words = hook(&worker, "startup");
    for rule in ["Use fathoms", "Plot reefs"] {
        assert_eq!(words.matches(rule).count(), 1, "{words}");
    }
    assert!(words.contains(units));
    assert!(!hook(&worker, "startup").contains("Use fathoms"));
    assert!(!record(&worker).to_string().contains("Use fathoms"));
    assert!(
        refused(&live, &["share", &worker, "--out", "copy"], &[])
            .1
            .contains("private")
    );
    refused(&live, &["tasks", "pins", &task], &inside(&baseline));
    let listed = live.json(&["tasks", "--full", "--json"], &inside(&worker));
    assert!(!listed.to_string().contains(units));
    let opened = live.json(&["vault", "read", units, "--json"], &inside(&worker));
    assert!(
        opened["data"]["body"]
            .as_str()
            .unwrap()
            .contains("Use fathoms")
    );

    write("wiki/decisions/metric.md", "Use metres", "");
    write(
        units,
        "Use fathoms",
        "superseded_by: '[[wiki/decisions/metric]]'\n",
    );
    live.session("cd34ef56", json!({"handoffFrom":parent,"parent":parent}));
    let lock = live.home.join(".mesa/default/tasks.json.lock");
    std::fs::create_dir(&lock).unwrap();
    let note = live.home.join("next.md");
    let (_, why) = refused(
        &live,
        &[
            "handoff",
            &worker,
            "--note",
            note.to_str().unwrap(),
            "--agent",
            "codex",
        ],
        &[],
    );
    assert!(why.contains("stopped successor"), "{why}");
    assert!(record(&worker)["endedAt"].is_null());
    std::fs::remove_dir(lock).unwrap();
    let successor = handoff(&worker);
    assert!(
        record(&successor)["goal"]
            .as_str()
            .unwrap()
            .contains("started by session cd34ef56")
    );
    assert_eq!(record(&successor)["brief"], true);
    assert_eq!(
        record(&successor)["goal"]
            .as_str()
            .unwrap()
            .matches("mesa report done")
            .count(),
        1
    );
    let words = hook(&successor, "startup");
    assert!(
        words.contains("superseded") && !words.contains("Use fathoms"),
        "{words}"
    );
    assert_eq!(words.matches("Plot reefs").count(), 1);
    assert!(pins(&[])["pins"][0]["warning"].is_string());
    pins(&["--unpin", chart]);
    let words = hook(&successor, "compact");
    assert!(!words.contains("Plot reefs") && !words.contains("Use fathoms"));
    std::fs::remove_file(live.home.join("vault").join(units)).unwrap();
    assert!(pins(&[])["pins"][0]["warning"].is_string());
    assert!(!hook(&successor, "compact").contains("Use fathoms"));

    // An ended worker's cached Stop reply and last terminal line are also private.
    let mut ended = record(&worker);
    ended["finalReply"] = json!({"text":"Private stop reply","at":"2026-01-01T11:00:00.000Z"});
    ended["lastOutput"] = json!("Private terminal line");
    live.write(
        &format!(".mesa/default/sessions/{worker}.json"),
        &ended.to_string(),
    );
    for args in [
        &["show", &worker, "--json"][..],
        &["sessions", "--full", "--json"],
    ] {
        let view = live.json(args, &inside(&baseline)).to_string();
        assert!(!view.contains("Private stop reply") && !view.contains("Private terminal line"));
    }

    let retry = |id: &str, project: &str| {
        live.json(
            &["report", "failed", "Private reef detail", "--json"],
            &inside(id),
        );
        let view = live.json(&["tasks", "show", &task, "--json"], &inside(&baseline));
        assert!(!view.to_string().contains("Private reef detail"));
        for args in [
            &["reports", "--json"][..],
            &["show", id, "--json"],
            &["sessions", "--full", "--json"],
            &["sessions", "cd34ef56", "--children", "--json"],
        ] {
            let data = live.json(args, &inside(&baseline));
            assert!(
                !data.to_string().contains("Private reef detail"),
                "{args:?}"
            );
        }
        assert!(!hook(id, "compact").contains("Private task decisions"));
        live.json(&["tasks", "retry", &task, "--json"], &[]);
        start(&task, project)
    };
    pins(&["--pin", "wiki/decisions/metric.md"]);
    let second = retry(&successor, "lantern-cove");
    let mut shared = record(&second);
    shared["permissionMode"] = json!("shared");
    let file = format!(".mesa/default/sessions/{second}.json");
    let private = live.read(&file);
    live.write(&file, &shared.to_string());
    assert!(!hook(&second, "startup").contains("Use metres"));
    live.write(&file, &private);
    let words = hook(&second, "startup");
    assert!(
        words.contains("Use metres") && !words.contains("Plot reefs"),
        "{words}"
    );
    write("wiki/decisions/metric.md", "Use feet", "");
    let words = hook(&second, "compact");
    assert!(
        words.contains("Decision changed")
            && !words.contains("Use metres")
            && !words.contains("Use feet"),
        "{words}"
    );
    write("wiki/decisions/metric.md", "Use metres", "");
    // Only a fresh session can swap. Model an assigned worker before its first prompt.
    let mut fresh = record(&second);
    fresh.as_object_mut().unwrap().remove("goal");
    fresh["lastState"]["state"] = json!("idle");
    live.write(&file, &fresh.to_string());
    live.json(&["swap", &second, "codex", "--json"], &[]);
    assert_eq!(hook(&second, "startup").matches("Use metres").count(), 1);
    let outside = retry(&second, "my-app");
    let words = hook(&outside, "startup");
    assert!(!words.contains("Use metres") && !words.contains("wiki/decisions/"));
    live.json(
        &["report", "done", "Chart ready", "--json"],
        &inside(&outside),
    );
    assert_eq!(
        live.json(&["tasks", "show", &task, "--json"], &[])["data"]["state"],
        "succeeded"
    );
    assert!(
        live.read("vault/wiki/decisions/metric.md")
            .contains("Use metres")
    );

    let ad_hoc = live.json(
        &["worker", "lantern-cove", "First chart", "--json"],
        &inside(parent),
    );
    for original in [
        start(&plan(), "lantern-cove"),
        ad_hoc["data"]["worker"].as_str().unwrap().to_owned(),
    ] {
        live.json(
            &["report", "done", "First chart ready", "--json"],
            &inside(&original),
        );
        if ad_hoc["data"]["worker"] == original {
            live.json(&["stop", &original, "--json"], &[]);
            live.tool("claude", common::bots::CLAUDE);
        }
        let more = live.json(
            &["worker", "--follow", &original, "Mark buoys", "--json"],
            &inside("cd34ef56"),
        );
        let worker = more["data"]["worker"].as_str().unwrap();
        if ad_hoc["data"]["worker"] == original {
            assert_eq!(record(worker)["resumedFrom"], original);
        }
        let follow = more["data"]["task"].as_str().unwrap();
        live.json(
            &[
                "tasks",
                "pins",
                follow,
                "--pin",
                "wiki/decisions/metric.md",
                "--json",
            ],
            &[],
        );
        assert!(hook(worker, "compact").contains("Use metres"));
        let next = handoff(worker);
        let next = record(&next);
        assert_eq!(next["task"], follow);
        assert!(next["goal"].as_str().unwrap().starts_with("Mark buoys"));
    }

    // A private report follows the coordinator even when the person pinned the rule.
    let current = "cd34ef56";
    assert!(record(current)["pinContext"].is_null());
    assert!(
        !live
            .read(".mesa/default/tasks.json")
            .contains("Private reef detail")
    );
    let payload = json!({"hook_event_name":"Stop","session_id":"parent-turn","last_assistant_message":"Working."});
    let (status, out, err) = live.run(
        &["hook", "claude", "--continues"],
        &payload.to_string(),
        &inside(current),
    );
    assert_eq!(status, Some(0), "{err}");
    assert!(out.contains("News from your child sessions"), "{out}");
    assert!(record(current)["pinContext"].is_string());
    std::fs::remove_file(
        live.home
            .join(format!(".mesa/default/sessions/{parent}.json")),
    )
    .unwrap();
    assert!(
        refused(&live, &["share", prior, "--out", "copy"], &[])
            .1
            .contains("private")
    );
}
