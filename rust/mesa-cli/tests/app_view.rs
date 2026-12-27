//! The app cases of `mesa view` (tests/cases), each run by tests/common.

use crate::common;

use common::bots::{once, record};
use common::{Live, case, until};
use serde_json::json;

#[test]
fn view_help() {
    case("view-help", &["view", "--help"], 0);
}

#[test]
fn view_json() {
    case("view-json", &["view", "lantern-cove", "--json"], 2);
}

#[test]
fn view_no_terminal_json() {
    case(
        "view-no-terminal-json",
        &["view", "lantern-cove", "--json"],
        2,
    );
}

const CONVERSATION: &str = "5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11";
const AUTO: &str = "⏵⏵ auto mode on (shift+tab to cycle)";

/// A `Live` with a fake `claude` that logs its argv and a window running `command` with
/// `remain-on-exit` enabled.
fn claude_window(command: &str) -> (Live, String) {
    let live = Live::new();
    live.tool(
        "claude",
        r#"case "$1" in --version) echo '2.1.357 (Claude Code)'; exit 0 ;; agents) echo '[]'; exit 0 ;; esac
printf '%s ' "$@" >> "$HOME/argv"; echo >> "$HOME/argv"
exec sleep 60"#,
    );
    let window = live.window(command);
    let stays = [
        "-L",
        "mesa-default",
        "set-option",
        "-g",
        "remain-on-exit",
        "on",
    ];
    assert!(live.tmux(&stays).status.success());
    (live, window)
}

/// A Claude Code in a terminal whose screen ends in `footer`, and whose hooks named `auto`; each `claude` that starts
/// writes its arguments to `argv` and stays.
fn in_terminal(id: &str, footer: &str, fields: serde_json::Value) -> Live {
    // As Mesa opens one: it takes /exit, and stays once its agent is gone. No shell, as a stop types
    // nothing in one; it quits between two of the stop's looks, so tmux's hook tells first.
    let quits = "exec perl -e '<STDIN>; select undef, undef, undef, 0.3'";
    let (live, window) = claude_window(&format!("echo '{footer}'; {quits}"));
    live.write(
        &format!(".claude/projects/-lantern/{CONVERSATION}.jsonl"),
        "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"Add a lantern\"}}\n",
    );
    let event = json!({"at": "2026-01-01T10:00:00.000Z", "agent": "claude",
        "event": "UserPromptSubmit", "mesaSessionId": id, "agentSessionId": CONVERSATION,
        "payload": {"session_id": CONVERSATION, "permission_mode": "auto"}});
    live.write(
        &format!(".mesa/default/sessions/events/{id}.jsonl"),
        &format!("{event}\n"),
    );
    let mut record = fields;
    record["tmux"] = json!({"socket": "mesa", "session": "mesa", "window": window});
    record["agentSessionId"] = json!(CONVERSATION);
    live.session(id, record);
    live
}

#[test]
fn chat_switch_resumes_claude_settings_from_before_this_window() {
    let id = "c0dea019";
    let live = in_terminal(id, AUTO, json!({}));
    let reply = json!({"type":"assistant","timestamp":"2025-12-10T11:22:33.000Z","effort":"high",
        "message":{"model":"claude-opus-5-5","role":"assistant","usage":{"input_tokens":123}}});
    live.write(
        &format!(".claude/projects/-lantern/{CONVERSATION}.jsonl"),
        &format!("{reply}\n"),
    );
    let said = live.json(&["sessions", "view", id, "structured", "--json"], &[]);
    assert_eq!(said["ok"], true, "{said}");
    let argv = once(&live, "argv", "--resume");
    assert!(
        argv.contains("--model claude-opus-5-5 --effort high"),
        "{argv}"
    );
}

/// Claude Code starts in one mode in a terminal and in another in Chat, unless it is told.
#[test]
fn chat_switch_preserves_settings_for_claude() {
    let id = "c0dea010";
    let live = in_terminal(id, AUTO, json!({"model": "sonnet", "effort": "high"}));
    let said = live.json(&["sessions", "view", id, "structured", "--json"], &[]);
    assert_eq!(said["ok"], true, "{said}");
    let argv = once(&live, "argv", "--resume");
    assert!(argv.contains("--permission-mode auto"), "{argv}");
    assert!(argv.contains("--model sonnet --effort high"), "{argv}");
    let controls = live.json(&["sessions", "controls", id, "--json"], &[]);
    assert_eq!(controls["data"]["mode"], "auto");
    assert_eq!(controls["data"]["model"], "sonnet");
    assert_eq!(controls["data"]["effort"], "high");
    assert_eq!(record(&live, id)["agentMode"], "auto");
    live.write("argv", "");
    let switched = live.json(&["sessions", "view", id, "terminal", "--json"], &[]);
    assert_eq!(switched["ok"], true, "{switched}");
    let argv = once(&live, "argv", "--resume");
    assert!(
        argv.contains("--permission-mode auto --model sonnet --effort high"),
        "{argv}"
    );
}

#[test]
fn chat_switch_preserves_settings_for_a_restricted_bot() {
    let id = "c0dea011";
    let live = in_terminal(
        id,
        AUTO,
        json!({"permissionMode": "ask", "model": "sonnet", "effort": "low"}),
    );
    let said = live.json(&["sessions", "view", id, "structured", "--json"], &[]);
    assert_eq!(said["ok"], true, "{said}");
    let argv = once(&live, "argv", "--resume");
    assert!(argv.contains("--permission-mode manual"), "{argv}");
    assert!(argv.contains("--model sonnet --effort low"), "{argv}");
    let controls = live.json(&["sessions", "controls", id, "--json"], &[]);
    assert_eq!(controls["data"]["mode"], "manual", "{controls}");
    assert_eq!(controls["data"]["model"], "sonnet");
    assert_eq!(controls["data"]["effort"], "low");
}

/// Picked with no prompt after it: the hooks still say `auto`.
#[test]
fn a_mode_picked_on_the_screen_goes_to_chat_too() {
    let id = "c0dea012";
    let live = in_terminal(id, "? for shortcuts", json!({}));
    let said = live.json(&["sessions", "view", id, "structured", "--json"], &[]);
    assert_eq!(said["ok"], true, "{said}");
    let argv = once(&live, "argv", "--resume");
    assert!(argv.contains("--permission-mode default"), "{argv}");
}

/// Stopped in the mode picked on the screen, it comes back in that one and not in its hooks'.
#[test]
fn a_stopped_terminal_comes_back_in_the_mode_its_screen_had() {
    let id = "c0dea013";
    let live = in_terminal(id, "? for shortcuts", json!({}));
    let stopped = live.json(&["stop", id, "--json"], &[]);
    assert_eq!(stopped["ok"], true, "{stopped}");
    assert_eq!(record(&live, id)["agentMode"], "default");
    let said = live.json(&["resume", id, "--json"], &[]);
    assert_eq!(said["ok"], true, "{said}");
    let argv = once(&live, "argv", "--resume");
    assert!(argv.contains("--permission-mode default"), "{argv}");
}

/// `in_terminal` with its window named as Mesa names one; that name.
fn named(id: &str, footer: &str, fields: serde_json::Value) -> (Live, String) {
    let live = in_terminal(id, footer, fields);
    let mut found = record(&live, id);
    let window = found["tmux"]["window"].as_str().unwrap().to_owned();
    let name = format!("claude-{id}");
    let renamed = live.tmux(&["-L", "mesa-default", "rename-window", "-t", &window, &name]);
    assert!(renamed.status.success(), "{renamed:?}");
    found["tmux"]["window"] = json!(name);
    live.session(id, found);
    (live, name)
}

/// The windows named `name`: whether each is dead.
fn windows(live: &Live, name: &str) -> Vec<bool> {
    let list = [
        "-L",
        "mesa-default",
        "list-windows",
        "-a",
        "-F",
        "#{window_name} #{pane_dead}",
    ];
    String::from_utf8_lossy(&live.tmux(&list).stdout)
        .lines()
        .filter_map(|line| line.strip_prefix(name))
        .map(|dead| dead.trim() == "1")
        .collect()
}

/// tmux's own hook tells of the exit while `mesa stop` still waits for it, and once more after.
#[test]
fn a_stopped_terminal_keeps_its_mode_when_tmux_tells_of_its_exit_too() {
    let id = "c0dea014";
    let (live, name) = named(id, "? for shortcuts", json!({}));
    let mesa = env!("CARGO_BIN_EXE_mesa");
    let died = format!("run-shell \"'{mesa}' hook tmux pane-died mesa {name}\"");
    let hook = ["-L", "mesa-default", "set-hook", "-g", "pane-died", &died];
    assert!(live.tmux(&hook).status.success());
    let stopped = live.json(&["stop", id, "--json"], &[]);
    assert_eq!(stopped["ok"], true, "{stopped}");
    live.json(&["hook", "tmux", "pane-died", "mesa", &name, "--json"], &[]);
    let said = live.json(&["resume", id, "--json"], &[]);
    assert_eq!(said["ok"], true, "{said}");
    let argv = once(&live, "argv", "--resume");
    assert!(argv.contains("--permission-mode default"), "{argv}");
}

/// Asleep after a turn a hook ended, then stopped: the mode is the one kept as it fell asleep.
#[test]
fn a_session_stopped_in_its_sleep_comes_back_in_the_mode_it_slept_in() {
    let id = "c0dea015";
    let live = in_terminal(
        id,
        "? for shortcuts",
        json!({"agentMode": "default", "sleeping": {"at": "2026-01-01T11:00:00.000Z"},
            "lastState": {"state": "done", "confidence": 1, "at": "2026-01-01T10:00:00.000Z", "source": "hook"}}),
    );
    assert!(
        live.tmux(&["-L", "mesa-default", "kill-server"])
            .status
            .success()
    );
    let stopped = live.json(&["stop", id, "--json"], &[]);
    assert_eq!(stopped["ok"], true, "{stopped}");
    let said = live.json(&["resume", id, "--json"], &[]);
    assert_eq!(said["ok"], true, "{said}");
    let argv = once(&live, "argv", "--resume");
    assert!(argv.contains("--permission-mode default"), "{argv}");
}

/// A Structured Claude session with no messages yet switches to Terminal with its own session id.
#[test]
fn a_claude_chat_without_a_transcript_switches_to_terminal_with_its_session_id() {
    let id = "c0dea017";
    let (live, window) = claude_window("exec sleep 60");
    live.session(
        id,
        json!({
            "view": "structured",
            "tmux": {"socket": "mesa", "session": "mesa", "window": window},
            "agentSessionId": CONVERSATION,
        }),
    );
    let said = live.json(&["sessions", "view", id, "terminal", "--json"], &[]);
    assert_eq!(said["ok"], true, "{said}");
    let argv = once(&live, "argv", "--session-id");
    assert!(
        argv.contains(&format!("--session-id {CONVERSATION}")),
        "{argv}"
    );
    assert!(!argv.contains("--resume"), "{argv}");
}

/// Woken while it is still falling asleep: the old window goes, and the sleep leaves the new one.
#[test]
fn a_session_woken_as_it_falls_asleep_has_one_window_and_stays() {
    let id = "c0dea016";
    let (live, name) = named(id, AUTO, json!({}));
    // An agent that takes its time to quit, its mode gone from its screen meanwhile.
    let target = format!("=mesa:={name}");
    let slow =
        format!("echo '{AUTO}'; exec perl -e '$|=1; <STDIN>; print qq(\\e[2J\\e[H); sleep 60'");
    let slow = [
        "-L",
        "mesa-default",
        "respawn-window",
        "-k",
        "-t",
        &target,
        &slow,
    ];
    assert!(live.tmux(&slow).status.success());
    let set = live.json(
        &["config", "set", "sessions.sleepAfterMinutes", "1", "--json"],
        &[],
    );
    assert_eq!(set["ok"], true, "{set}");
    std::thread::scope(|s| {
        let sleep = s.spawn(|| live.json(&["sleep", "--json"], &[]));
        until("it is falling asleep", || {
            !record(&live, id)["sleeping"].is_null()
        });
        // Past the Escape and the /exit, which are for the old one; then a wake that failed before.
        std::thread::sleep(std::time::Duration::from_secs(1));
        let dead = [
            "-L",
            "mesa-default",
            "new-window",
            "-d",
            "-t",
            "=mesa:",
            "-n",
            &name,
            "true",
        ];
        assert!(live.tmux(&dead).status.success());
        until("the other one is dead", || {
            windows(&live, &name) == [false, true]
        });
        let woke = live.json(&["wake", id, "--json"], &[]);
        assert_eq!(woke["ok"], true, "{woke}");
        sleep.join().unwrap();
    });
    assert_eq!(windows(&live, &name), [false]);
    let woken = record(&live, id);
    assert!(woken["sleeping"].is_null() && woken["switching"].is_null());
    assert_eq!(woken["events"].as_array().unwrap().len(), 1, "{woken}");
    let argv = once(&live, "argv", "--resume");
    assert!(argv.contains("--permission-mode auto"), "{argv}");
}
