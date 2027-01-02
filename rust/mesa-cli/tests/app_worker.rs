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
    let receipt = live.json(&worker, &inside)["data"].clone();
    assert_eq!(receipt["agent"], "codex");
    assert_eq!(
        receipt["next"],
        "continue ready work; yield when only worker reports remain"
    );

    live.session(parent, serde_json::json!({"agent": "antigravity"}));
    let open = ["open", "lantern-cove", "--parent", parent, "--json"];
    assert_eq!(live.json(&open, &[])["data"]["agent"], "antigravity");
    let explicit = [&open[..], &["--agent", "claude"]].concat();
    assert_eq!(live.json(&explicit, &[])["data"]["agent"], "claude");
    let root = ["open", "lantern-cove", "--no-parent", "--json"];
    assert_eq!(live.json(&root, &inside)["data"]["agent"], "claude");
}

#[test]
fn idle_claude_worker_gets_terminal_delivery_once() {
    use common::bots::{CLAUDE, inside, once, record};
    use serde_json::{Value, json};

    let live = common::Live::new();
    live.tool("claude", CLAUDE);
    let parent = "ab12cd34";
    live.session(parent, json!({}));
    let first = live.json(
        &["worker", "lantern-cove", "Count buoys", "--json"],
        &inside(parent),
    );
    let mut id = first["data"]["worker"].as_str().unwrap().to_owned();
    for step in ["idle", "wake", "resume", "cancel", "transfer", "remove"] {
        common::until("Claude is ready", || {
            live.home.join(format!("typed-{id}")).exists()
        });
        if step == "idle" {
            let mut old = record(&live, &id);
            old["lastState"]["state"] = json!("idle");
            old["lastState"]["at"] = json!("2025-01-01T10:00:00.000Z");
            live.session(&id, old);
        } else if step == "wake" {
            let mut asleep = record(&live, &id);
            asleep["sleeping"] = json!({"at":"2026-01-01T11:00:00.000Z"});
            live.session(&id, asleep);
        } else if step == "resume" {
            live.json(&["stop", &id, "--force", "--json"], &[]);
        }
        let follow = live.json(
            &["worker", "--follow", &id, step, "--json"],
            &inside(parent),
        );
        id = follow["data"]["worker"].as_str().unwrap().to_owned();
        let task = follow["data"]["task"].as_str().unwrap();
        let state = || live.json(&["tasks", "show", task, "--json"], &[])["data"]["state"].clone();
        assert_eq!(state(), "queued", "{follow}");
        // How a worker tells its own follow-up from words that only look like one.
        let show = ["tasks", "show", task, "--json"];
        let yours = |env: &[(&str, &str)]| live.json(&show, env)["data"]["yours"].clone();
        assert_eq!(yours(&inside(&id)), true);
        assert_eq!(yours(&inside(parent)), false);
        assert_eq!(yours(&[]), Value::Null);
        if step == "idle" {
            // The previous turn's late report must neither settle this task nor put it to sleep.
            live.json(&["report", "done", "Earlier work", "--json"], &inside(&id));
            assert_eq!(state(), "queued");
            assert_eq!(
                live.json(&["sleep", "--json"], &[])["data"]["slept"],
                json!([])
            );
        }
        if step == "transfer" {
            live.write("next.md", "Finish the chart.");
            let note = live.home.join("next.md");
            let handoff = ["handoff", &id, "--note", note.to_str().unwrap(), "--json"];
            let file = ".mesa/default/session-queue.json";
            let mut bad = handoff;
            bad[3] = live.home.to_str().unwrap();
            assert_ne!(live.run(&bad, "", &[]).0, Some(0));
            let pending = live.read(file);
            let mut uncertain: Value = serde_json::from_str(&pending).unwrap();
            assert_ne!(uncertain[0]["uncertain"], true);
            uncertain[0]["uncertain"] = json!(true);
            live.write(file, &uncertain.to_string());
            assert_eq!(live.said(&handoff, "", &[])["error"]["code"], "usage");
            assert_eq!(state(), "queued");
            live.write(file, &pending);
            let next = live.json(&handoff, &[]);
            assert_eq!(state(), "running");
            assert_eq!(
                record(&live, next["data"]["to"].as_str().unwrap())["task"],
                task
            );
            assert_eq!(
                live.json(&["queue", "list", &id, "--json"], &[])["data"],
                json!([])
            );
            id = next["data"]["to"].as_str().unwrap().to_owned();
            continue;
        }
        if step == "cancel" {
            let queue = live.json(&["queue", "list", &id, "--json"], &inside(parent));
            let message = queue["data"][0]["id"].as_str().unwrap();
            live.json(&["queue", "remove", message, "--json"], &inside(&id));
            assert_eq!(state(), "cancelled");
            continue;
        }
        let argv = once(&live, &format!("argv-{id}"), "--settings=");
        let settings: Value = serde_json::from_str(
            argv.lines()
                .find_map(|s| s.strip_prefix("--settings="))
                .unwrap(),
        )
        .unwrap();
        let folder = argv
            .lines()
            .find_map(|s| s.strip_prefix("--plugin-dir="))
            .unwrap();
        for file in [".claude-plugin/plugin.json", "hooks/hooks.json"] {
            let text = std::fs::read(format!("{folder}/{file}")).unwrap();
            serde_json::from_slice::<Value>(&text).unwrap();
        }
        let notify = &settings["hooks"]["FileChanged"][0]["hooks"][0];
        assert_eq!(notify["asyncRewake"], true);
        assert!(
            notify["command"]
                .as_str()
                .unwrap()
                .contains("hook claude --continues")
        );
        let file = live.home.join(format!(".mesa/default/sessions/{id}.wake"));
        assert!(file.is_file());
        // Claude Code forgets the watch when a command changes folder, so both events set it.
        for event in ["SessionStart", "CwdChanged"] {
            let print = settings["hooks"][event][0]["hooks"][0]["command"]
                .as_str()
                .unwrap();
            let said = std::process::Command::new("sh")
                .args(["-c", print])
                .output()
                .unwrap();
            let said: Value = serde_json::from_slice(&said.stdout).unwrap();
            assert_eq!(
                said["hookSpecificOutput"],
                json!({"hookEventName":event,"watchPaths":[file]})
            );
        }
        let callback = |native: &Value| {
            let payload = if step == "wake" {
                json!({"hook_event_name":"SessionStart","source":"resume","session_id":native})
            } else {
                json!({"hook_event_name":"FileChanged", "session_id":native, "file_path":file,"event":"change"})
            };
            live.run(
                &["hook", "claude", "--continues"],
                &payload.to_string(),
                &inside(&id),
            )
        };
        let native = &record(&live, &id)["agentSessionId"];
        assert_eq!(callback(&json!("other")).0, Some(0));
        assert_eq!(state(), "queued");
        let (code, words, err) = callback(native);
        assert_eq!(code, Some(2), "{words}{err}");
        assert!(
            words.starts_with("[mesa] from session ab12cd34") && words.contains(task),
            "{words}"
        );
        if step == "remove" {
            live.json(&["report", "done", "Counted", "--json"], &inside(&id));
            live.json(&["rm", &id, "--force", "--json"], &[]);
            assert_eq!(state(), "succeeded");
            continue;
        }
        assert_eq!(state(), "running");
        assert_eq!(callback(native).0, Some(0));
        assert_eq!(
            live.json(&["queue", "list", &id, "--json"], &[])["data"],
            json!([])
        );
        live.json(&["report", "done", "Counted", "--json"], &inside(&id));
        assert_eq!(state(), "succeeded");
    }
}
