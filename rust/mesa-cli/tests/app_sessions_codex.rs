//! What `mesa sessions` reads of a Codex session from its last hook, its rollout and its pane:
//! one case per way a state stuck on codex-cli 0.177.4 (#1469), recorded live, content invented.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use serde_json::{Value, json};

const ID: &str = "c0de1469";
const THREAD: &str = "01a27c19-5f92-7100-adb6-05484cabc3f9";
const ROLLOUT: &str = ".codex/sessions/2026/12/15/rollout-2026-12-15T16-46-07-01a27c19-5f92-7100-adb6-05484cabc3f9.jsonl";

const RULE: &str = "────────────────────────────────────────";
const ASKING: &str = "    ▸ Running touch tide-pool.txt; sleep 15

  Would you like to run the following command?

  Environment: local

  $ touch tide-pool.txt; sleep 15

› 1. Yes, proceed (y)
  2. Yes, and don't ask again for commands that start with `touch` (p)
  3. No, and tell Codex what to do differently (esc)

  Press enter to confirm or esc to cancel";

/// The pane above its composer: `status` over the box, `hint` in the footer.
fn composer(status: &str, hint: &str) -> String {
    format!(
        "{status}\n\n{RULE}\n› Ask Codex to do anything\n{RULE}\n  GPT-6-Luna high · ~/lantern-cove\n  ← for agents · {hint}"
    )
}

fn working() -> String {
    composer("• Working (4s • esc to interrupt)", "? for shortcuts")
}

fn resting(said: &str) -> String {
    composer(said, "? for shortcuts")
}

/// A hook event of turn `turn` at second `s`.
fn hook(event: &str, turn: &str, s: &str) -> Value {
    json!({"at": format!("2026-12-15T23:47:{s}Z"), "agent": "codex", "event": event, "mesaSessionId": ID,
        "agentSessionId": THREAD, "payload": {"session_id": THREAD, "turn_id": turn,
        "transcript_path": format!("~/{ROLLOUT}"), "hook_event_name": event}})
}

/// A rollout line: turn `turn` started, or ended as `kind` says.
fn turn(kind: &str, turn: &str, s: &str) -> Value {
    json!({"timestamp": format!("2026-12-15T23:47:{s}Z"), "type": "event_msg", "payload": {"type": kind, "turn_id": turn}})
}

fn lines(entries: &[Value]) -> String {
    entries.iter().map(|e| format!("{e}\n")).collect()
}

/// A live Codex session with these hooks, rollout and pane.
fn session(hooks: &[Value], rollout: &[Value], pane: &str) -> Live {
    let live = Live::new();
    live.write("pane.txt", pane);
    let window = live.window(&format!(
        "cat '{}'; sleep 60",
        live.home.join("pane.txt").display()
    ));
    live.session(
        ID,
        json!({"agent": "codex", "agentSessionId": THREAD,
            "tmux": {"socket": "mesa", "session": "mesa", "window": window}}),
    );
    live.write(
        &format!(".mesa/default/sessions/events/{ID}.jsonl"),
        &lines(hooks),
    );
    if !rollout.is_empty() {
        live.write(ROLLOUT, &lines(rollout));
    }
    let last = pane.lines().last().unwrap().trim();
    for _ in 0..100 {
        let shown = live.tmux(&["-L", "mesa-default", "capture-pane", "-p", "-t", "mesa"]);
        if String::from_utf8_lossy(&shown.stdout).contains(last) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    live
}

/// The state and source `mesa sessions` gives that session.
fn state(hooks: &[Value], rollout: &[Value], pane: &str) -> (String, String) {
    let live = session(hooks, rollout, pane);
    let listed = live.json(&["sessions", "--json"], &[]);
    let rows = listed["data"].as_array().unwrap();
    let row = rows.iter().find(|r| r["id"] == ID).unwrap();
    let text = |key: &str| row["lastState"][key].as_str().unwrap().to_owned();
    (text("state"), text("source"))
}

fn reads(hooks: &[Value], rollout: &[Value], pane: &str, expected: (&str, &str)) {
    let (state, source) = state(hooks, rollout, pane);
    assert_eq!((state.as_str(), source.as_str()), expected);
}

#[test]
fn a_plain_turn_works_then_rests() {
    let asked = hook("UserPromptSubmit", "t1", "13.814");
    let started = turn("task_started", "t1", "13.657");
    reads(
        std::slice::from_ref(&asked),
        std::slice::from_ref(&started),
        &working(),
        ("working", "hook"),
    );
    reads(
        &[asked, hook("Stop", "t1", "34.995")],
        &[started, turn("task_complete", "t1", "35.123")],
        &resting("• hi"),
        ("idle", "hook"),
    );
}

/// The event log cuts a long path; the thread's id still finds its rollout.
#[test]
fn a_rollout_whose_logged_path_was_cut_still_ends_a_turn() {
    let mut asked = hook("UserPromptSubmit", "t1", "13.814");
    asked["payload"]["transcript_path"] = json!("~/.codex/sessions/2026/12/15/rollout-...");
    let rollout = [
        turn("task_started", "t1", "13.657"),
        turn("task_complete", "t1", "22.687"),
    ];
    reads(&[asked], &rollout, &resting("• hi"), ("idle", "listing"));
}

#[test]
fn a_prompt_on_screen_waits() {
    reads(
        &[hook("PermissionRequest", "t1", "17.179")],
        &[turn("task_started", "t1", "13.657")],
        ASKING,
        ("waiting-permission", "hook"),
    );
}

/// No hook fires at an approval: the next is PostToolUse, when the command ends.
#[test]
fn an_allowed_prompt_works_while_its_command_runs() {
    reads(
        &[hook("PermissionRequest", "t1", "17.179")],
        &[turn("task_started", "t1", "13.657")],
        &working(),
        ("working", "tmux"),
    );
}

#[test]
fn a_denied_prompt_and_an_interrupted_turn_rest_without_their_interrupt_hook() {
    let rollout = [
        turn("task_started", "t1", "13.657"),
        turn("turn_aborted", "t1", "42.700"),
    ];
    let pane = resting("■ Conversation interrupted - use /feedback if something went wrong");
    for last in ["PermissionRequest", "UserPromptSubmit"] {
        reads(
            &[hook(last, "t1", "17.179")],
            &rollout,
            &pane,
            ("idle", "listing"),
        );
    }
}

/// Codex fires no Stop for a turn that ends in an error.
#[test]
fn a_turn_that_ends_in_an_error_rests() {
    reads(
        &[hook("UserPromptSubmit", "t1", "21.642")],
        &[
            turn("task_started", "t1", "20.033"),
            turn("task_complete", "t1", "22.687"),
        ],
        &resting("■ The 'tide-9' model is not supported."),
        ("idle", "listing"),
    );
}

/// `mesa wait` begun after the turn's last hook still ends with it.
#[test]
fn wait_ends_with_a_turn_that_fires_no_stop() {
    let started = turn("task_started", "t1", "20.033");
    let live = session(
        &[hook("UserPromptSubmit", "t1", "21.642")],
        std::slice::from_ref(&started),
        &working(),
    );
    let waited = std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(1_500));
            live.write(
                ROLLOUT,
                &lines(&[started, turn("task_complete", "t1", "22.687")]),
            );
        });
        live.json(&["wait", ID, "--timeout", "15", "--json"], &[])
    });
    assert_eq!(waited["data"]["sessions"][0]["state"], "idle", "{waited}");
}

#[test]
fn a_late_hook_of_a_turn_that_is_over_rests() {
    reads(
        &[hook("PostToolUse", "t1", "35.900")],
        &[
            turn("task_started", "t1", "13.657"),
            turn("task_complete", "t1", "35.123"),
        ],
        &resting("• done"),
        ("idle", "listing"),
    );
}

#[test]
fn a_missed_prompt_hook_still_works_and_still_waits() {
    let hooks = [hook("Stop", "t1", "34.995")];
    let rollout = [
        turn("task_started", "t1", "13.657"),
        turn("task_complete", "t1", "35.123"),
        turn("task_started", "t2", "36.561"),
    ];
    // The marker moves to the footer while the answer streams.
    let streaming = composer("• ## The light beneath the cliffs", "esc to interrupt");
    reads(&hooks, &rollout, &streaming, ("working", "listing"));
    reads(&hooks, &rollout, ASKING, ("waiting-permission", "tmux"));
}

/// A wait stands when neither the rollout nor the pane says it is over.
#[test]
fn a_wait_on_a_screen_mesa_does_not_know_stands() {
    reads(
        &[hook("PermissionRequest", "t1", "17.179")],
        &[turn("task_started", "t1", "13.657")],
        "  Let the harbor server use your calendar?\n\n  enter to submit",
        ("waiting-permission", "hook"),
    );
}

#[test]
fn without_a_rollout_the_pane_ends_a_turn() {
    let hooks = [hook("UserPromptSubmit", "t1", "13.814")];
    reads(&hooks, &[], &resting("• hi"), ("idle", "tmux"));
    reads(&hooks, &[], &working(), ("working", "hook"));
}

/// What the agent wrote about a prompt is not a prompt.
#[test]
fn an_answer_that_quotes_a_prompt_is_not_one() {
    let quoted = "• Codex asks: Would you like to run the following command?\n  Press enter to confirm or esc to cancel";
    reads(
        &[hook("UserPromptSubmit", "t1", "13.814")],
        &[turn("task_started", "t1", "13.657")],
        &composer(quoted, "esc to interrupt"),
        ("working", "hook"),
    );
}

#[test]
fn the_folder_trust_screen_waits_on_a_person() {
    let pane = "  Folder access\n  ~/lantern-cove\n\n  Trust this folder? Codex can read, edit, and run files here.\n\n› 1. Trust and continue\n  2. Back to Agent Command Center\n\n  enter continue · esc back · ⌃c quit";
    reads(&[], &[], pane, ("waiting-question", "tmux"));
}

/// In `trust` mode Codex reviews by itself and still fires PermissionRequest: nobody is asked, so
/// it is no wait on the board and no notice in the Inbox. A person's own prompt is both.
#[test]
fn a_prompt_codex_reviews_itself_asks_nobody() {
    for (reviewer, state, notices) in [
        ("auto_review", "working", 0),
        ("user", "waiting-permission", 1),
    ] {
        let live = Live::new();
        let window = live.window("sleep 60");
        live.session(
            ID,
            json!({"agent": "codex", "agentSessionId": THREAD,
                "tmux": {"socket": "mesa", "session": "mesa", "window": window}}),
        );
        let context = json!({"timestamp": "2026-12-15T23:47:13.798Z", "type": "turn_context",
            "payload": {"turn_id": "t1", "approvals_reviewer": reviewer}});
        live.write(
            ROLLOUT,
            &lines(&[turn("task_started", "t1", "13.657"), context]),
        );
        let mut payload = hook("PermissionRequest", "t1", "17.179")["payload"].clone();
        payload["transcript_path"] = json!(live.home.join(ROLLOUT));
        payload["tool_name"] = json!("Bash");
        payload["tool_input"] = json!({"command": "touch tide-pool.txt"});
        let env = [("MESA_SESSION_ID", ID)];
        let (code, out, err) = live.run(&["hook", "codex"], &payload.to_string(), &env);
        assert_eq!(code, Some(0), "{out}{err}");
        let listed = live.json(&["sessions", "--json"], &[]);
        let row = &listed["data"].as_array().unwrap()[0];
        assert_eq!(row["lastState"]["state"], state, "{reviewer}: {row}");
        let inbox = live.json(&["notifications", "--json"], &[]);
        let asked = inbox.to_string().matches("input-required").count();
        assert_eq!(asked.min(1), notices, "{reviewer}: {inbox}");
    }
}
