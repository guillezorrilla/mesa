//! The app cases of `mesa sessions` (tests/cases), each run by tests/common.

use crate::common;

use common::{Live, case};

#[test]
fn example_006_sessions() {
    case("example-006-sessions", &["sessions"], 0);
}

#[test]
fn example_024_sessions() {
    case("example-024-sessions", &["sessions", "--json"], 0);
}

#[test]
fn example_028_sessions() {
    case("example-028-sessions", &["sessions", "--tree"], 0);
}

#[test]
fn example_029_sessions() {
    case(
        "example-029-sessions",
        &["sessions", "b2c3d4e5", "--children", "--json"],
        3,
    );
}

#[test]
fn sessions_all_archived_json() {
    case(
        "sessions-all-archived-json",
        &["sessions", "--all", "--archived", "--json"],
        2,
    );
}

#[test]
fn sessions_archived_text() {
    case("sessions-archived-text", &["sessions", "--archived"], 0);
}

#[test]
fn sessions_children_json() {
    case(
        "sessions-children-json",
        &["sessions", "--children", "--json"],
        2,
    );
}

#[test]
fn sessions_children_tree() {
    case(
        "sessions-children-tree",
        &["sessions", "b2c3d4e5", "--children", "--tree"],
        2,
    );
}

#[test]
fn sessions_config_help() {
    case("sessions-config-help", &["sessions", "config", "--help"], 0);
}

#[test]
fn sessions_config_json() {
    case(
        "sessions-config-json",
        &["sessions", "config", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn sessions_controls_bad_id_json() {
    case(
        "sessions-controls-bad-id-json",
        &["sessions", "controls", "NOT-AN-ID", "--json"],
        3,
    );
}

#[test]
fn sessions_controls_help() {
    case(
        "sessions-controls-help",
        &["sessions", "controls", "--help"],
        0,
    );
}

#[test]
fn sessions_controls_json() {
    case(
        "sessions-controls-json",
        &["sessions", "controls", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn sessions_help() {
    case("sessions-help", &["sessions", "--help"], 0);
}

#[test]
fn sessions_id_json() {
    case("sessions-id-json", &["sessions", "b2c3d4e5", "--json"], 2);
}

#[test]
fn sessions_mode_help() {
    case("sessions-mode-help", &["sessions", "mode", "--help"], 0);
}

#[test]
fn sessions_mode_json() {
    case(
        "sessions-mode-json",
        &["sessions", "mode", "b2c3d4e5", "x", "--json"],
        3,
    );
}

#[test]
fn sessions_model_help() {
    case("sessions-model-help", &["sessions", "model", "--help"], 0);
}

#[test]
fn sessions_model_json() {
    case(
        "sessions-model-json",
        &["sessions", "model", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn sessions_tree_json() {
    case("sessions-tree-json", &["sessions", "--tree", "--json"], 0);
}

#[test]
fn sessions_view_help() {
    case("sessions-view-help", &["sessions", "view", "--help"], 0);
}

#[test]
fn sessions_view_json() {
    case(
        "sessions-view-json",
        &["sessions", "view", "b2c3d4e5", "x", "--json"],
        2,
    );
}

#[test]
fn sessions_view_text() {
    case(
        "sessions-view-text",
        &["sessions", "view", "b2c3d4e5", "grid"],
        2,
    );
}

// A Claude Code in stream-json that answers each control request as the real one does: init
// first, then a success naming the model or mode it was set to.
const STREAM_CLAUDE: &str = r#"[ "$1" = agents ] && { echo '[]'; exit 0; }
echo '{"type":"system","subtype":"init","model":"claude-sonnet-4-5","permissionMode":"default","session_id":"5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11"}'
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
  case "$line" in
    *'"subtype":"set_model"'*) key=model ;;
    *'"subtype":"set_permission_mode"'*) key=mode ;;
    *) continue ;;
  esac
  value=$(printf '%s' "$line" | sed -n "s/.*\"$key\":\"\([^\"]*\)\".*/\1/p")
  printf '{"type":"control_response","response":{"subtype":"success","request_id":"%s","response":{"%s":"%s"}}}\n' "$id" "$key" "$value"
done
"#;

/// `sessions model` and `sessions mode` on a live Structured session: its host (`mesa host`)
/// runs in the case's own tmux over a scripted claude, and each change is confirmed by it.
#[test]
fn sessions_model_and_mode_change_a_live_session() {
    let live = Live::new();
    live.tool("claude", STREAM_CLAUDE);
    let id = "c0de1234";
    live.session(
        id,
        serde_json::json!({"view": "structured", "agentSessionId": "5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11"}),
    );
    // The pane stays after the host ends, so a failure can show what it said.
    let host = format!("'{}' host {id} 2>&1; sleep 30", env!("CARGO_BIN_EXE_mesa"));
    let started = live.tmux(&["new-session", "-d", "-s", "host", &host]);
    assert!(started.status.success(), "{started:?}");
    let journal = format!(".mesa/default/sessions/journals/{id}.jsonl");
    let socket = live.home.join(format!(".mesa/default/hosts/{id}.sock"));
    let ready = std::time::Instant::now();
    while !(socket.exists() && live.home.join(&journal).exists()) {
        if ready.elapsed().as_secs() > 20 {
            let pane = live.tmux(&["capture-pane", "-p", "-t", "host"]);
            panic!(
                "the host did not start: {}{}",
                String::from_utf8_lossy(&pane.stdout),
                String::from_utf8_lossy(&pane.stderr)
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    let model = live.json(&["sessions", "model", id, "opus", "--json"], &[]);
    assert_eq!(model["ok"], true, "{model}");
    assert_eq!(model["data"]["model"], "opus", "{model}");
    let record: serde_json::Value =
        serde_json::from_str(&live.read(&format!(".mesa/default/sessions/{id}.json"))).unwrap();
    assert_eq!(record["model"], "opus");

    let mode = live.json(&["sessions", "mode", id, "plan", "--json"], &[]);
    assert_eq!(mode["data"]["mode"], "plan", "{mode}");
    // The host journalled the agent's confirmation the command waited for.
    assert!(
        live.read(&journal)
            .contains(r#""response":{"mode":"plan"}"#)
    );
}

/// A live Code Mode conversation in a Terminal session, last written by Claude Code 2.1.337, with a
/// `claude` on PATH that answers its version as `installed` and prints its other arguments.
fn code_mode_session(live: &Live, id: &str, fields: serde_json::Value, installed: &str) {
    const CONVERSATION: &str = "5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11";
    live.tool(
        "claude",
        &format!(
            r#"case "$1" in --version) echo '{installed} (Claude Code)'; exit 0 ;; agents) echo '[]'; exit 0 ;; esac
printf '%s\n' "$@" > "$HOME/claude-args""#
        ),
    );
    live.write(
        &format!(".claude/projects/-lantern/{CONVERSATION}.jsonl"),
        concat!(
            r#"{"type":"user","version":"2.1.337","message":{"role":"user","content":"Add a lantern"}}"#,
            "\n",
            r#"{"type":"repl-mode","replMode":true}"#,
            "\n"
        ),
    );
    let mut record = fields;
    record["agentSessionId"] = CONVERSATION.into();
    live.session(id, record);
}

/// A Claude Code that cannot resume Code Mode in `claude -p`: the row says its Chat reads the
/// transcript, and the switch to Structured is refused before its agent is stopped. A newer one
/// installed under it switches as any session does.
#[test]
fn sessions_code_mode_chat_reads_the_transcript_on_an_older_claude() {
    for (installed, chat) in [("2.1.337", Some("transcript")), ("2.1.348", None)] {
        let live = Live::new();
        let id = "c0de5678";
        let window = live.window("sleep 60");
        let tmux = serde_json::json!({"socket": "mesa", "session": "mesa", "window": window});
        code_mode_session(&live, id, serde_json::json!({"tmux": tmux}), installed);
        let board = live.json(&["sessions", "--json"], &[]);
        let row = board["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap();
        assert_eq!(row["alive"], true, "{row}");
        assert_eq!(row["chat"].as_str(), chat, "{row}");
        if chat.is_some() {
            let (code, out, _) =
                live.run(&["sessions", "view", id, "structured", "--json"], "", &[]);
            assert_eq!(code, Some(2), "{out}");
            assert!(
                out.contains("Code Mode") && out.contains("2.1.339"),
                "{out}"
            );
        }
    }
}

/// An interrupted Claude turn fires no Stop hook: its transcript says the agent rests, until the
/// next prompt's hook.
#[test]
fn sessions_an_interrupted_claude_turn_reads_idle() {
    let live = Live::new();
    let (id, conversation) = ("c0dedead", "7a1d2c11-90be-4c55-8f0a-6d2f1b7c3e02");
    live.tool("claude", "echo '[]'");
    let window = live.window("sleep 60");
    let tmux = serde_json::json!({"socket": "mesa", "session": "mesa", "window": window});
    live.session(
        id,
        serde_json::json!({"tmux": tmux, "agentSessionId": conversation}),
    );
    let state = |prompted: &str| {
        let event = serde_json::json!({"at": prompted, "agent": "claude",
            "event": "UserPromptSubmit", "mesaSessionId": id, "agentSessionId": conversation,
            "payload": {"session_id": conversation}});
        live.write(
            &format!(".mesa/default/sessions/events/{id}.jsonl"),
            &format!("{event}\n"),
        );
        let board = live.json(&["sessions", "--json"], &[]);
        let rows = board["data"].as_array().unwrap();
        rows.iter().find(|r| r["id"] == id).unwrap()["lastState"]["state"].clone()
    };
    let stopped = serde_json::json!({"type": "user", "timestamp": "2026-01-01T10:00:05.000Z", "message":
        {"role": "user", "content": [{"type": "text", "text": "[Request interrupted by user]"}]}});
    live.write(
        &format!(".claude/projects/-lantern/{conversation}.jsonl"),
        &format!("{stopped}\n{{\"type\":\"last-prompt\"}}\n"),
    );
    assert_eq!(state("2026-01-01T10:00:01.000Z"), "idle");
    assert_eq!(state("2026-01-01T10:00:09.000Z"), "working");
}

/// The host keeps a Code Mode conversation in Code Mode: `claude -p` is told so in its settings.
#[test]
fn host_resumes_a_code_mode_conversation_in_code_mode() {
    let live = Live::new();
    let id = "c0de9abc";
    code_mode_session(
        &live,
        id,
        serde_json::json!({"view": "structured"}),
        "2.1.348",
    );
    let (code, out, err) = live.run(&["host", id], "", &[]);
    assert_eq!(code, Some(0), "{out}{err}");
    let args = live.read("claude-args");
    assert!(args.contains("--resume"), "{args}");
    assert!(
        args.contains(r#"--settings={"env":{"CLAUDE_CODE_EXPERIMENTAL_CODE_MODE":"1"}}"#),
        "{args}"
    );
}

/// `sessions <id> --children` as an agent in a window reads it (MESA_SESSION_ID): its crew's
/// agent-view rows, oldest first, each with its newest report.
#[test]
fn sessions_children_in_the_agent_view() {
    let live = Live::new();
    let (parent, older, newer) = ("aa000001", "bb000002", "cc000003");
    live.session(parent, serde_json::json!({}));
    live.session(newer, serde_json::json!({"parent": parent, "startedAt": "2026-01-01T12:00:00.000Z", "goal": "write the docs"}));
    live.session(older, serde_json::json!({"parent": parent, "startedAt": "2026-01-01T11:00:00.000Z", "gitBranch": "feat/tide"}));
    live.session("dd000004", serde_json::json!({}));
    let crew = live.json(
        &["sessions", parent, "--children", "--json"],
        &[("MESA_SESSION_ID", parent)],
    );
    // An agent's few fields per child (agentCrewRow), not the board row the app reads.
    let row = |id: &str, started: &str| {
        serde_json::json!({"id": id, "project": "lantern-cove", "agent": "claude",
            "kind": "interactive", "state": "done", "confidence": 0.85, "parent": parent,
            "alive": false, "startedAt": started, "diff": {"added": 1, "removed": 0}})
    };
    let mut first = row(older, "2026-01-01T11:00:00.000Z");
    first["branch"] = "feat/tide".into();
    let expected = serde_json::json!([first, row(newer, "2026-01-01T12:00:00.000Z")]);
    assert_eq!(crew["data"], expected);
    let full = live.json(&["sessions", parent, "--children", "--json"], &[]);
    assert!(full["data"][0]["decision"].is_object(), "{full}");
}

/// A record in another profile without `agentSessionId` (a queued or never-started session) does
/// not stop `mesa sessions` from listing this profile's sessions.
#[test]
fn sessions_read_another_profile_record_without_agent_session_id() {
    let live = Live::new();
    live.session("aa000001", serde_json::json!({}));
    let queued = serde_json::json!({
        "id": "bb000002", "kind": "interactive", "project": "tide-pool", "agent": "claude",
        "tmux": {"socket": "mesa", "session": "mesa", "window": "@bb000002"},
        "startedAt": "2026-01-01T10:00:00.000Z",
        "lastState": {"state": "queued", "confidence": 1, "at": "2026-01-01T10:00:00.000Z", "source": "hook"},
        "events": [],
    });
    live.write(".mesa/other/sessions/bb000002.json", &queued.to_string());
    let listed = live.json(&["sessions", "--json"], &[]);
    let ids: Vec<&str> = listed["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert_eq!(ids, ["aa000001"], "{listed}");
}

/// A limited session whose reset has passed is told "Continue." once, with its receipt, and the
/// next pass has nothing to send.
#[test]
fn continue_limited_types_continue_once_with_a_receipt() {
    let live = Live::new();
    live.json(
        &[
            "config",
            "set",
            "sessions.continueAfterLimit",
            "true",
            "--json",
        ],
        &[],
    );
    // An agent's window: what is typed into it shows there.
    let window = live.window("cat");
    live.session(
        "ab12cd34",
        serde_json::json!({
            "tmux": {"socket": "mesa", "session": "mesa", "window": window},
            "limited": {"at": "2026-01-01T10:00:00.000Z", "resets": "2026-01-01T12:00:00.000Z"},
        }),
    );
    let pass =
        || live.json(&["sessions", "continue-limited", "--json"], &[])["data"]["sessions"].clone();
    let first = pass();
    assert_eq!(first[0]["status"], "delivered", "{first}");
    assert!(first[0]["receipt"].is_object(), "{first}");
    let record = live.read(".mesa/default/sessions/ab12cd34.json");
    assert!(!record.contains("\"limited\""), "{record}");
    assert_eq!(pass(), serde_json::json!([]));
    let pane = live.tmux(&["-L", "mesa-default", "capture-pane", "-p", "-t", &window]);
    let pane = String::from_utf8_lossy(&pane.stdout).into_owned();
    // Typed once: the terminal's echo, and cat's copy of the line.
    assert_eq!(pane.matches("Continue.").count(), 2, "{pane}");
}

#[test]
fn continue_limited_is_refused_while_off_and_waits_for_the_reset() {
    let live = common::Live::new();
    let (status, out, _) = live.run(&["sessions", "continue-limited", "--json"], "", &[]);
    assert_eq!(status, Some(2), "{out}");
    assert!(out.contains("sessions.continueAfterLimit"), "{out}");
    live.json(
        &[
            "config",
            "set",
            "sessions.continueAfterLimit",
            "true",
            "--json",
        ],
        &[],
    );
    let ahead = "2999-01-01T00:00:00.000Z";
    live.session(
        "ab12cd34",
        serde_json::json!({"limited": {"at": "2026-01-01T10:00:00.000Z", "resets": ahead}}),
    );
    let passed = live.json(&["sessions", "continue-limited", "--json"], &[]);
    assert_eq!(
        passed["data"]["sessions"],
        serde_json::json!([{"session": "ab12cd34", "status": "waiting", "reason": format!("its limit resets at {ahead}")}])
    );
    let record = live.read(".mesa/default/sessions/ab12cd34.json");
    assert!(record.contains("\"limited\""), "{record}");
}

/// `claude agents` is given 2 s, and on a busy Mac takes longer: no record is broken, and the
/// sessions are listed from what it said last.
#[test]
fn a_slow_claude_does_not_fail_the_list() {
    let live = common::Live::new();
    live.session("ab12cd34", serde_json::json!({}));
    let before = live.read(".mesa/default/sessions/ab12cd34.json");
    live.tool("claude", "[ \"$1\" = agents ] && exec /bin/sleep 5\n");
    let listed = live.said(&["sessions", "--json"], "", &[]);
    assert_eq!(listed["data"][0]["id"], "ab12cd34", "{listed}");
    // Without a window only the listing could say it still runs: it is not taken for over.
    let state = &listed["data"][0]["lastState"]["state"];
    assert_eq!(state, "idle", "{listed}");
    assert_eq!(live.read(".mesa/default/sessions/ab12cd34.json"), before);
    // What did not answer is not kept as an empty answer.
    assert!(
        !live
            .home
            .join(".mesa/default/sessions/listing.json")
            .exists()
    );
}

#[test]
fn a_record_that_does_not_read_is_still_told() {
    let live = common::Live::new();
    live.session("ab12cd34", serde_json::json!({}));
    let file = live.home.join(".mesa/default/sessions/ab12cd34.json");
    std::fs::write(file, b"\xff").unwrap();
    let said = live.said(&["sessions", "--json"], "", &[]);
    let why = common::message(&said);
    assert!(why.ends_with("a session record does not read"), "{said}");
}

#[test]
fn sessions_follow_codex_rename_without_a_listing() {
    let live = Live::new();
    let id = "aa000001";
    let thread = "5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11";
    live.session(
        id,
        serde_json::json!({"agent":"codex","agentSessionId":thread,"agentName":"auto-title"}),
    );
    let board = || live.json(&["sessions", "--full", "--json"], &[])["data"][0].clone();
    assert_eq!(board()["agentName"], "auto-title");
    let index = ".codex/session_index.jsonl";
    let first = format!("{{\"id\":\"{thread}\",\"thread_name\":\"tides\"}}\n");
    live.write(index, &first);
    assert_eq!(board()["agentName"], "tides");
    live.json(&["rename", id, "mine", "--json"], &[]);
    live.write(
        index,
        &format!("{first}{{\"id\":\"{thread}\",\"thread_name\":\"harbor\"}}\n"),
    );
    let row = board();
    assert_eq!(row["agentName"], "harbor");
    assert_eq!(row["name"], "mine");
}

#[test]
fn session_pr_discovery_skips_show_even_with_other_branches() {
    let live = Live::new();
    live.session("aa000001", serde_json::json!({}));
    live.session("bb000002", serde_json::json!({"gitBranch": "tide"}));
    live.tool("gh", r#"echo "$1" >> "$HOME/asked"; echo '[]'"#);
    let shown = live.json(&["show", "aa000001", "--json"], &[]);
    assert_eq!(shown["data"]["id"], "aa000001");
    assert!(!live.home.join("asked").exists(), "{}", live.read("asked"));
}

#[test]
fn session_pr_discovery_shares_a_list_and_a_missed_branch_between_overlapping_looks() {
    use serde_json::json;
    let live = Live::new();
    live.write(".mesa/default/pr-branches.json", "broken cache");
    live.session("aa000001", json!({"gitBranch": "tide"}));
    let mut pr = json!({"number": 7, "title": "Tide", "url": "https://github.com/acme/cove/pull/7",
        "headRefName": "tide", "isCrossRepository": false, "state": "OPEN", "isDraft": false,
        "updatedAt": "2026-01-01T00:00:00Z", "mergedAt": null, "closedAt": null});
    live.write("head", &json!([pr]).to_string());
    pr["isCrossRepository"] = json!(true);
    live.write("list", &json!(vec![pr; 100]).to_string());
    // Run a second board before gh returns each answer. Only the outer look can start another.
    live.tool(
        "gh",
        r#"
case "$1 $2" in
  '--version '|'auth status') exit 0 ;;
  'pr list') case "$5" in --head) kind=head ;; *) kind=list ;; esac ;;
  *) exit 97 ;;
esac
echo "$kind" >> "$HOME/asked"
if [ -n "$OUTER" ]; then
  OUTER= "$OUTER" sessions --all --json > "$HOME/during-$kind" || exit 1
fi
if [ "$kind" = head ] && [ "$6" != tide ]; then echo '[]'; else cat "$HOME/$kind"; fi
"#,
    );
    let args = ["sessions", "--all", "--json"];
    let first = live.json(&args, &[("OUTER", env!("CARGO_BIN_EXE_mesa"))]);
    assert_eq!(first["data"][0]["pr"]["number"], 7, "{first}");
    for kind in ["list", "head"] {
        let during: serde_json::Value =
            serde_json::from_str(&live.read(&format!("during-{kind}"))).unwrap();
        assert_eq!(during["ok"], true);
    }
    assert_eq!(live.json(&args, &[])["data"][0]["pr"]["number"], 7);
    assert_eq!(live.read("asked"), "list\nhead\n");

    // Five misses per look, including negative answers kept for the rest of the minute.
    for n in 1..=6 {
        live.session(
            &format!("bb00000{n}"),
            json!({"gitBranch": format!("new-{n}")}),
        );
    }
    for (count, outer) in [(6, ""), (7, env!("CARGO_BIN_EXE_mesa")), (7, "")] {
        live.json(&args, &[("OUTER", outer)]);
        assert_eq!(
            live.read("asked"),
            format!("list\n{}", "head\n".repeat(count))
        );
    }
    // The competing look during the last miss still saw the previous good answer.
    let during: serde_json::Value = serde_json::from_str(&live.read("during-head")).unwrap();
    assert!(
        during["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["pr"]["number"] == 7)
    );

    // An unregistered project's session still shows but must not trigger an auth probe.
    live.session("cc000001", json!({"project": "gone", "gitBranch": "old"}));
    live.tool("gh", r#"echo "$1" >> "$HOME/probed"; exit 1"#);
    let listed = live.json(&args, &[]);
    assert!(
        listed["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == "cc000001")
    );
    assert!(!live.home.join("probed").exists());
}
