//! The app cases of `mesa fork` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::bots::{mesa, once, record, refused};
use common::{Live, case};
use serde_json::json;

#[test]
fn fork_help() {
    case("fork-help", &["fork", "--help"], 0);
}

#[test]
fn fork_json() {
    case("fork-json", &["fork", "b2c3d4e5", "--json"], 3);
}

#[test]
fn fork_no_profile_json() {
    case(
        "fork-no-profile-json",
        &["--profile", "work", "fork", "b2c3d4e5", "--json"],
        3,
    );
}

const CONVERSATION: &str = "5f0c6a52-27a4-4f4e-9d1e-3c1b2f0a9e11";

/// The fork of a Chat of `agent`, whose program is `tool`: its id.
fn forked(live: &Live, agent: &str, tool: &str) -> String {
    live.tool(agent, tool);
    let chat = json!({"agent": agent, "view": "structured", "agentSessionId": CONVERSATION,
        "goal": "Count the boats"});
    live.session("c0de1234", chat);
    let fork = mesa(live, &["fork", "c0de1234"], &[]);
    let id = fork["id"].as_str().unwrap().to_owned();
    assert_eq!(record(live, &id)["view"], "structured", "{fork}");
    id
}

#[test]
fn a_claude_chats_fork_is_a_chat_on_a_copy() {
    let live = Live::new();
    let tool = r#"case "$1" in agents) echo '[]'; exit 0 ;; --version) echo 2.1.358; exit 0 ;; esac
printf '%s\n' "$@" > "$HOME/claude-args"
while IFS= read -r line; do printf '%s\n' "$line" >> "$HOME/claude-told"; done"#;
    let id = forked(&live, "claude", tool);
    let args = once(&live, "claude-args", "--session-id");
    let own = record(&live, &id)["agentSessionId"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(own, CONVERSATION);
    let words = format!("--resume\n{CONVERSATION}\n--fork-session\n--session-id\n{own}\n");
    assert!(args.contains(&words), "{args}");
    // The goal was the first conversation's.
    mesa(&live, &["send", &id, "And the oars"], &[]);
    let told = once(&live, "claude-told", "And the oars");
    assert!(!told.contains("Count the boats"), "{told}");
}

/// Codex's own file of the conversation, which it writes at the first message.
fn rollout(live: &Live) {
    let day = live.home.join(".codex/sessions/2026/12/01");
    std::fs::create_dir_all(&day).unwrap();
    let name = format!("rollout-2026-12-01T10-00-00-{CONVERSATION}.jsonl");
    std::fs::write(day.join(name), "").unwrap();
}

#[test]
fn a_codex_chat_with_nothing_said_is_not_forked() {
    let live = Live::new();
    live.tool("codex", "exit 0");
    let chat = json!({"agent": "codex", "view": "structured", "agentSessionId": CONVERSATION});
    live.session("c0de1234", chat);
    let (code, why) = refused(&live, &["fork", "c0de1234"], &[]);
    assert_eq!(code, "usage");
    assert!(why.contains("has no message yet"), "{why}");
}

#[test]
fn a_codex_that_opens_no_thread_says_why_and_ends() {
    let live = Live::new();
    rollout(&live);
    let tool = r#"[ "$1" = app-server ] || exit 0
while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*) echo '{"id":"initialize#1","result":{}}' ;;
    *'"method":"thread/fork"'*) echo '{"id":"thread/fork#2","error":{"code":-32600,"message":"missing source rollout"}}' ;;
  esac
done"#;
    let id = forked(&live, "codex", tool);
    common::until("it ended", || {
        mesa(&live, &["show", &id], &[])["lastState"]["state"] == "done"
    });
    let chat = live.run(&["chat", &id], "", &[]).1;
    assert!(
        chat.contains("Codex could not open this conversation: missing source rollout"),
        "{chat}"
    );
}

#[test]
fn a_codex_chats_fork_is_a_chat_on_a_copy() {
    let live = Live::new();
    let tool = r#"[ "$1" = app-server ] || exit 0
while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*) echo '{"id":"initialize#1","result":{}}' ;;
    *'"method":"thread/fork"'*)
      printf '%s\n' "$line" > "$HOME/codex-forked"
      echo '{"id":"thread/fork#2","result":{"thread":{"id":"copy-1"},"model":"gpt-9-tern"}}' ;;
  esac
done"#;
    rollout(&live);
    let id = forked(&live, "codex", tool);
    let asked = once(&live, "codex-forked", "thread/fork");
    assert!(asked.contains(CONVERSATION), "{asked}");
    common::until("its own thread is on the record", || {
        record(&live, &id)["agentSessionId"] == "copy-1"
    });
}
