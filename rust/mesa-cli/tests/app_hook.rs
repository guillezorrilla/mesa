//! The app cases of `mesa hook` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn hook_outside_session() {
    case("hook-outside-session", &["hook", "claude", "Stop"], 0);
}

#[test]
fn hook_tmux_other_event_json() {
    case(
        "hook-tmux-other-event-json",
        &[
            "hook",
            "tmux",
            "window-renamed",
            "lantern-cove",
            "claude-b2c3d4e5",
            "--json",
        ],
        0,
    );
}

#[test]
fn hook_tmux_pane_died_no_id_text() {
    case(
        "hook-tmux-pane-died-no-id-text",
        &["hook", "tmux", "pane-died", "lantern-cove", "zsh"],
        0,
    );
}

#[test]
fn hook_tmux_pane_died_unknown_json() {
    case(
        "hook-tmux-pane-died-unknown-json",
        &[
            "hook",
            "tmux",
            "pane-died",
            "lantern-cove",
            "claude-b2c3d4e5",
            "--json",
        ],
        0,
    );
}

#[test]
fn hook_tmux_pane_died_unknown() {
    case(
        "hook-tmux-pane-died-unknown",
        &[
            "hook",
            "tmux",
            "pane-died",
            "lantern-cove",
            "claude-zzzzzzzz",
        ],
        0,
    );
}

#[test]
fn a_turn_that_ends_on_a_usage_limit_marks_the_session_until_a_prompt() {
    let live = common::Live::new();
    let asid = "c0ffee00-0000-4000-8000-000000000001";
    live.session("ab12cd34", serde_json::json!({"agentSessionId": asid}));
    let env = [("MESA_SESSION_ID", "ab12cd34")];
    let hook = |event: &str, said: &str| {
        let payload = serde_json::json!({"session_id": asid, "hook_event_name": event, "last_assistant_message": said});
        let (status, out, err) =
            live.run(&["hook", "claude", "--json"], &payload.to_string(), &env);
        assert_eq!(status, Some(0), "{out}{err}");
    };
    let record = || -> serde_json::Value {
        serde_json::from_str(&live.read(".mesa/default/sessions/ab12cd34.json")).unwrap()
    };
    hook("Stop", "You've hit your limit \u{b7} resets 2pm (UTC)");
    let limited = &record()["limited"];
    assert!(
        limited["resets"]
            .as_str()
            .unwrap()
            .ends_with("T14:00:00.000Z"),
        "{limited}"
    );
    // A turn that ends on an API error fires StopFailure instead; a limit there reads idle.
    hook(
        "StopFailure",
        "You've hit your session limit \u{b7} resets 3pm (UTC)",
    );
    assert!(
        record()["limited"]["resets"]
            .as_str()
            .unwrap()
            .ends_with("T15:00:00.000Z")
    );
    assert_eq!(record()["lastState"]["state"], "idle");
    hook("UserPromptSubmit", "");
    assert!(record().get("limited").is_none());
    hook("Stop", "You've hit your limit");
    hook("Stop", "Done, the tests pass.");
    assert!(record().get("limited").is_none());
}

#[test]
fn the_event_log_keeps_no_word_of_a_slack_ask_however_short_its_opening() {
    let live = common::Live::new();
    let asid = "c0ffee00-0000-4000-8000-000000000001";
    live.session("ab12cd34", serde_json::json!({"agentSessionId": asid}));
    for (opening, kept) in [
        ("[mesa] ", "[mesa] "),
        ("", ""),
        (&*"a".repeat(300), "aaa..."),
    ] {
        let prompt = format!("{opening}```untrusted-slack-text\nlanternwords\n```\n\nAnswer.");
        let payload = serde_json::json!({"session_id": asid, "hook_event_name": "UserPromptSubmit", "prompt": prompt});
        let env = [("MESA_SESSION_ID", "ab12cd34")];
        let (status, out, err) = live.run(&["hook", "claude"], &payload.to_string(), &env);
        assert_eq!(status, Some(0), "{out}{err}");
        let log = live.read(".mesa/default/sessions/events/ab12cd34.jsonl");
        assert!(!log.contains("lanternwords"), "{log}");
        let last: serde_json::Value = serde_json::from_str(log.lines().last().unwrap()).unwrap();
        let logged = last["payload"]["prompt"].as_str().unwrap();
        assert!(logged.ends_with(kept), "{logged}");
    }
}

#[test]
fn the_active_agent_chooses_its_subagent_model() {
    use serde_json::json;

    let live = common::Live::new();
    let id = "c0ffee00-0000-4000-8000-000000000001";
    let hook = |event: serde_json::Value| {
        let (code, out, err) = live.run(
            &["hook", "claude"],
            &event.to_string(),
            &[("MESA_SESSION_ID", "ab12cd34")],
        );
        assert_eq!(code, Some(0), "{err}");
        out
    };
    for (count, room) in [(1, true), (24, false)] {
        let additional: Vec<_> = (0..count)
            .map(|n| {
                json!({"project": format!("tide-pool-{n}"),
                "worktree": {"path": format!("/work/pool-{n}"), "branch": "test"}})
            })
            .collect();
        live.session(
            "ab12cd34",
            json!({"agentSessionId": id,
                "worktree": {"path": "/work/lantern-cove", "branch": "test"},
                "additional": additional}),
        );
        let start =
            hook(json!({"hook_event_name": "SessionStart", "source": "startup", "session_id": id}));
        assert!(start.contains("Also in projects tide-pool-0"), "{start}");
        assert_eq!(start.contains("choose a supported model"), room, "{start}");
    }
    for input in [
        json!({"subagent_type": "Explore"}),
        json!({"subagent_type": "Explore", "model": "chosen"}),
    ] {
        let out = hook(json!({"hook_event_name": "PreToolUse", "session_id": id,
            "tool_name": "Agent", "tool_input": input}));
        assert!(out.trim().is_empty(), "{out}");
    }
}
