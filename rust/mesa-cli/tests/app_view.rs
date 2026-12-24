//! The app cases of `mesa view` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::bots::{once, record};
use common::{Live, case};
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

/// A Claude Code in a terminal whose screen ends in `footer`, and whose hooks named `auto`; each `claude` that starts
/// writes its arguments to `argv` and stays.
fn in_terminal(id: &str, footer: &str, fields: serde_json::Value) -> Live {
    let live = Live::new();
    live.tool(
        "claude",
        r#"case "$1" in --version) echo '2.1.357 (Claude Code)'; exit 0 ;; agents) echo '[]'; exit 0 ;; esac
printf '%s ' "$@" >> "$HOME/argv"; echo >> "$HOME/argv"
exec sleep 60"#,
    );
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
    // As Mesa opens one: it takes /exit, and stays once its agent is gone.
    let window = live.window(&format!("echo '{footer}'; read -r _"));
    let stays = [
        "-L",
        "mesa-default",
        "set-option",
        "-g",
        "remain-on-exit",
        "on",
    ];
    assert!(live.tmux(&stays).status.success());
    let mut record = fields;
    record["tmux"] = json!({"socket": "mesa", "session": "mesa", "window": window});
    record["agentSessionId"] = json!(CONVERSATION);
    live.session(id, record);
    live
}

/// Claude Code starts in one mode in a terminal and in another in Chat, unless it is told.
#[test]
fn claude_goes_to_chat_in_the_mode_its_terminal_was_in() {
    let id = "c0dea010";
    let live = in_terminal(id, AUTO, json!({}));
    let said = live.json(&["sessions", "view", id, "structured", "--json"], &[]);
    assert_eq!(said["ok"], true, "{said}");
    let argv = once(&live, "argv", "--resume");
    assert!(argv.contains("--permission-mode auto"), "{argv}");
    assert_eq!(record(&live, id)["agentMode"], "auto");
}

#[test]
fn a_bots_mode_holds_over_the_one_its_terminal_was_in() {
    let id = "c0dea011";
    let live = in_terminal(id, AUTO, json!({"permissionMode": "ask"}));
    let said = live.json(&["sessions", "view", id, "structured", "--json"], &[]);
    assert_eq!(said["ok"], true, "{said}");
    let argv = once(&live, "argv", "--resume");
    assert!(argv.contains("--permission-mode manual"), "{argv}");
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
