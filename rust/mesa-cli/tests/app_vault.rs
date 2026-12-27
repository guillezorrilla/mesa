//! The app cases of `mesa vault` (tests/cases), each run by tests/common.

use crate::common;

use common::bots::{mesa, record};
use common::case;
use serde_json::json;

#[test]
fn example_048_vault() {
    case(
        "example-048-vault",
        &[
            "vault",
            "save",
            "decision",
            "--title",
            "Fixed clock in tide tests",
            "--decision",
            "Tests take the clock as a parameter",
            "--rationale",
            "The flake was the wall clock at midnight",
            "--probability",
            "inject-clock=0.8",
            "--probability",
            "pin-tz=0.2",
            "--confidence",
            "0.8",
            "--json",
        ],
        2,
    );
}

#[test]
fn example_049_vault() {
    case(
        "example-049-vault",
        &[
            "vault",
            "save",
            "note",
            "--title",
            "Tide table sources",
            "--text",
            "The harbour office publishes them weekly.",
            "--json",
        ],
        0,
    );
}

#[test]
fn vault_bases_help() {
    case("vault-bases-help", &["vault", "bases", "--help"], 0);
}

#[test]
fn vault_bases_json() {
    case("vault-bases-json", &["vault", "bases", "--json"], 0);
}

#[test]
fn vault_capture_help() {
    case("vault-capture-help", &["vault", "capture", "--help"], 0);
}

#[test]
fn vault_capture_json() {
    case(
        "vault-capture-json",
        &["vault", "capture", "b2c3d4e5", "--json"],
        3,
    );
}

#[test]
fn vault_context_general_json() {
    case(
        "vault-context-general-json",
        &["vault", "context", "--general", "--json"],
        0,
    );
}

#[test]
fn vault_context_help() {
    case("vault-context-help", &["vault", "context", "--help"], 0);
}

#[test]
fn vault_context_json() {
    case("vault-context-json", &["vault", "context", "--json"], 2);
}

#[test]
fn vault_goals_help() {
    case("vault-goals-help", &["vault", "goals", "--help"], 0);
}

#[test]
fn vault_goals_json() {
    case("vault-goals-json", &["vault", "goals", "--json"], 2);
}

#[test]
fn vault_health_help() {
    case("vault-health-help", &["vault", "health", "--help"], 0);
}

#[test]
fn vault_health_json() {
    case("vault-health-json", &["vault", "health", "--json"], 0);
}

#[test]
fn vault_health_text() {
    case("vault-health-text", &["vault", "health"], 0);
}

#[test]
fn vault_init_help() {
    case("vault-init-help", &["vault", "init", "--help"], 0);
}

#[test]
fn vault_init_json() {
    case("vault-init-json", &["vault", "init", "--json"], 0);
}

#[test]
fn vault_init_text() {
    case("vault-init-text", &["vault", "init"], 0);
}

#[test]
fn vault_list_help() {
    case("vault-list-help", &["vault", "list", "--help"], 0);
}

#[test]
fn vault_list_json() {
    case("vault-list-json", &["vault", "list", "--json"], 0);
}

#[test]
fn vault_mcp_tools_json() {
    case(
        "vault-mcp-tools-json",
        &["vault", "mcp", "--tools", "--json"],
        0,
    );
}

#[test]
fn vault_mcp_tools_text() {
    case("vault-mcp-tools-text", &["vault", "mcp", "--tools"], 0);
}

#[test]
fn vault_open_help() {
    case("vault-open-help", &["vault", "open", "--help"], 0);
}

#[test]
fn vault_open_json() {
    case("vault-open-json", &["vault", "open", "--json"], 3);
}

#[test]
fn vault_open_note_json() {
    case(
        "vault-open-note-json",
        &["vault", "open", "index", "--json"],
        3,
    );
}

#[test]
fn vault_read_help() {
    case("vault-read-help", &["vault", "read", "--help"], 0);
}

#[test]
fn vault_read_index_json() {
    case(
        "vault-read-index-json",
        &["vault", "read", "index.md", "--json"],
        0,
    );
}

#[test]
fn vault_read_index_text() {
    case("vault-read-index-text", &["vault", "read", "index.md"], 0);
}

#[test]
fn vault_read_internal_json() {
    case(
        "vault-read-internal-json",
        &["vault", "read", ".obsidian", "--json"],
        2,
    );
}

#[test]
fn vault_read_json() {
    case(
        "vault-read-json",
        &["vault", "read", "README.md", "--json"],
        3,
    );
}

#[test]
fn vault_read_log_json() {
    case(
        "vault-read-log-json",
        &["vault", "read", "log.md", "--json"],
        0,
    );
}

#[test]
fn vault_read_missing_json() {
    case(
        "vault-read-missing-json",
        &["vault", "read", "notes/none.md", "--json"],
        3,
    );
}

#[test]
fn vault_read_missing_text() {
    case(
        "vault-read-missing-text",
        &["vault", "read", "nowhere.md"],
        3,
    );
}

#[test]
fn vault_read_nested_json() {
    case(
        "vault-read-nested-json",
        &["vault", "read", "wiki/none.md", "--json"],
        3,
    );
}

#[test]
fn vault_read_outside_json() {
    case(
        "vault-read-outside-json",
        &["vault", "read", "../x.md", "--json"],
        2,
    );
}

#[test]
fn vault_save_decision_accent_json() {
    case(
        "vault-save-decision-accent-json",
        &[
            "vault",
            "save",
            "decision",
            "--title",
            "Señor décision",
            "--decision",
            "We use tides",
            "--rationale",
            "Because",
            "--json",
        ],
        2,
    );
}

#[test]
fn vault_save_decision_bad_odds_json() {
    case(
        "vault-save-decision-bad-odds-json",
        &[
            "vault",
            "save",
            "decision",
            "--project",
            "lantern-cove",
            "--title",
            "Odds",
            "--decision",
            "d",
            "--rationale",
            "r",
            "--probability",
            "a=x",
            "--json",
        ],
        2,
    );
}

#[test]
fn vault_save_decision_general_text() {
    case(
        "vault-save-decision-general-text",
        &["vault", "save", "decision", "--title", "x", "--text", "y"],
        2,
    );
}

#[test]
fn vault_save_decision_help() {
    case(
        "vault-save-decision-help",
        &["vault", "save", "decision", "--help"],
        0,
    );
}

#[test]
fn vault_save_decision_json() {
    case(
        "vault-save-decision-json",
        &[
            "vault",
            "save",
            "decision",
            "--title",
            "x",
            "--decision",
            "x",
            "--rationale",
            "x",
            "--json",
        ],
        2,
    );
}

#[test]
fn vault_save_note_accent_json() {
    case(
        "vault-save-note-accent-json",
        &[
            "vault",
            "save",
            "note",
            "--title",
            "Café İstanbul tides",
            "--text",
            "Low at noon.",
            "--json",
        ],
        0,
    );
}

#[test]
fn vault_save_note_bad_path_json() {
    case(
        "vault-save-note-bad-path-json",
        &[
            "vault", "save", "note", "--path", "raw/x", "--title", "X", "--text", "x", "--json",
        ],
        2,
    );
}

#[test]
fn vault_save_note_help() {
    case(
        "vault-save-note-help",
        &["vault", "save", "note", "--help"],
        0,
    );
}

#[test]
fn vault_save_note_json() {
    case(
        "vault-save-note-json",
        &["vault", "save", "note", "--title", "x", "--json"],
        2,
    );
}

#[test]
fn vault_save_note_path_json() {
    case(
        "vault-save-note-path-json",
        &[
            "vault",
            "save",
            "note",
            "--path",
            "wiki/tides/sources",
            "--title",
            "Sources",
            "--text",
            "The harbour office and the port authority.",
            "--json",
        ],
        0,
    );
}

#[test]
fn vault_save_note_project_json() {
    case(
        "vault-save-note-project-json",
        &[
            "vault",
            "save",
            "note",
            "--project",
            "lantern-cove",
            "--title",
            "Low tide times",
            "--text",
            "Low tide at 06:10 and 18:25.",
            "--json",
        ],
        0,
    );
}

#[test]
fn vault_save_note_text() {
    case(
        "vault-save-note-text",
        &[
            "vault",
            "save",
            "note",
            "--title",
            "Harbour office hours",
            "--text",
            "Open from 08:00 to 16:00 on weekdays.",
        ],
        0,
    );
}

#[test]
fn vault_save_summary_help() {
    case(
        "vault-save-summary-help",
        &["vault", "save", "summary", "--help"],
        0,
    );
}

#[test]
fn vault_save_summary_json() {
    case(
        "vault-save-summary-json",
        &["vault", "save", "summary", "--json"],
        2,
    );
}

#[test]
fn vault_save_summary_no_session_json() {
    case(
        "vault-save-summary-no-session-json",
        &["vault", "save", "summary", "--json"],
        2,
    );
}

#[test]
fn vault_search_blank_json() {
    case(
        "vault-search-blank-json",
        &["vault", "search", " ", "--json"],
        2,
    );
}

#[test]
fn vault_search_empty_text() {
    case("vault-search-empty-text", &["vault", "search"], 2);
}

#[test]
fn vault_search_help() {
    case("vault-search-help", &["vault", "search", "--help"], 0);
}

#[test]
fn vault_search_json() {
    case("vault-search-json", &["vault", "search", "--json"], 2);
}

#[test]
fn vault_status_help() {
    case("vault-status-help", &["vault", "status", "--help"], 0);
}

#[test]
fn vault_status_json() {
    case("vault-status-json", &["vault", "status", "--json"], 0);
}

#[test]
fn vault_status_text() {
    case("vault-status-text", &["vault", "status"], 0);
}

fn codex_conversation() -> common::Live {
    let live = common::Live::new();
    let thread = "c0ffee00-0000-4000-8000-000000000001";
    live.session(
        "a1b2c3d4",
        json!({"agent":"codex", "agentSessionId":thread, "goal":"Check the tide"}),
    );
    let path = format!(".codex/sessions/2026/01/01/rollout-2026-01-01T10-00-00-{thread}.jsonl");
    let line = json!({"timestamp":"2026-01-01T10:00:01Z", "type":"response_item",
        "payload":{"type":"message","role":"assistant","content":"The tide is in."}});
    live.write(&path, &format!("{line}\n").repeat(10));
    live.tool(
        "codex",
        r#"case "$1" in
  --version) echo 'codex-cli 0.179.0' ;;
  exec) cat >/dev/null
    echo '{"type":"thread.started","thread_id":"t"}'
    echo '{"type":"item.completed","item":{"type":"agent_message","text":"[]"}}'
    echo '{"type":"turn.completed","usage":{}}' ;;
  *) exit 1 ;;
esac"#,
    );
    live
}

#[test]
fn manual_capture_uses_the_session_agent() {
    let live = codex_conversation();
    let done = mesa(&live, &["vault", "capture", "a1b2c3d4"], &[]);
    assert_eq!(done["ok"], true, "{done}");
}

#[test]
fn automatic_capture_uses_the_session_agent() {
    let live = codex_conversation();
    let env = [("MESA_SESSION_ID", "a1b2c3d4")];
    let event = r#"{"session_id":"c0ffee00-0000-4000-8000-000000000001","hook_event_name":"Stop"}"#;
    let (status, out, err) = live.run(&["hook", "codex"], event, &env);
    assert_eq!(status, Some(0), "{out}{err}");
    let session = record(&live, "a1b2c3d4");
    let run = session["capture"]["run"]
        .as_str()
        .unwrap_or_else(|| panic!("{session}"));
    assert_eq!(record(&live, run)["agent"], "codex");
}

const THREAD: &str = "c0ffee00-0000-4000-8000-000000000001";

fn claude_conversation(lines: &str) -> common::Live {
    let live = common::Live::new();
    live.session(
        "a1b2c3d4",
        json!({"agentSessionId": THREAD, "goal": "Check the tide"}),
    );
    live.write(&format!(".claude/projects/cove/{THREAD}.jsonl"), lines);
    live.tool("claude", r#"case "$1" in
  --version) echo '2.1.400 (Claude Code)' ;;
  -p) cat > "$HOME/capture-input"
    echo '{"type":"result","subtype":"success","is_error":false,"result":"[]","session_id":"s","total_cost_usd":0,"duration_ms":5}' ;;
esac"#);
    live
}

#[test]
fn capture_keeps_the_correction_after_large_tool_results() {
    let output = json!({"type":"tool_result","content":format!("RAW_LOG{}", "x".repeat(100_000))});
    let log = json!({"type":"user","timestamp":"2026-01-01T10:00:01Z",
        "message":{"role":"user","content":[output]}});
    let mixed = json!({"type":"user","timestamp":"2026-01-01T10:00:02Z",
        "message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"cmd","content":"RAW_LOG"},
            {"type":"text","text":"Use the daily tide feed."}]}});
    let ask = json!({"type":"assistant","timestamp":"2026-01-01T10:00:02Z",
        "message":{"role":"assistant","content":[{"type":"tool_use","name":"AskUserQuestion",
            "id":"q","input":{"questions":[{"question":"Which timezone?"}]}}]}});
    let answer = json!({"type":"user","timestamp":"2026-01-01T10:00:02.500Z",
        "message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"q",
            "content":"Which timezone? Use Pacific time."}]}});
    let reply = json!({"type":"assistant","timestamp":"2026-01-01T10:00:03Z",
        "message":{"role":"assistant","content":"Daily it is."}});
    let live = claude_conversation(&format!("{log}\n{ask}\n{mixed}\n{answer}\n{reply}\n"));
    let done = mesa(&live, &["vault", "capture", "a1b2c3d4"], &[]);
    assert_eq!(done["ok"], true, "{done}");
    let input = live.read("capture-input");
    assert!(!input.contains("RAW_LOG"));
    assert!(input.contains("[user] Which timezone? Use Pacific time."));
    assert!(input.contains("oldest 3 of 3 messages"));
    assert!(input.contains("[user] Use the daily tide feed."));
    assert!(input.contains("[assistant] Daily it is."));
    assert_eq!(
        record(&live, "a1b2c3d4")["capture"]["through"],
        "2026-01-01T10:00:03.000Z"
    );
}

#[test]
fn tool_results_do_not_trigger_automatic_capture() {
    let log = json!({"type":"user","timestamp":"2026-01-01T10:00:01Z",
        "message":{"role":"user","content":[{"type":"tool_result","content":"ok"}]}});
    let message = json!({"type":"user","timestamp":"2026-01-01T10:00:02Z",
        "message":{"role":"user","content":"Read the tide tables."}});
    for (row, expected) in [(message, true), (log, false)] {
        let live = claude_conversation(&format!("{row}\n").repeat(10));
        let event = json!({"session_id":THREAD,"hook_event_name":"Stop"});
        let (status, out, err) = live.run(
            &["hook", "claude"],
            &event.to_string(),
            &[("MESA_SESSION_ID", "a1b2c3d4")],
        );
        assert_eq!(status, Some(0), "{out}{err}");
        assert_eq!(
            record(&live, "a1b2c3d4")["capture"]["run"].is_string(),
            expected
        );
    }
}

#[test]
fn capture_resumes_between_equal_timestamps() {
    let row = |body: &str| {
        format!(
            "{}\n",
            json!({"type":"user","timestamp":"2026-01-01T10:00:01Z","message":{"role":"user","content":body}})
        )
    };
    let live = claude_conversation(&format!(
        "{}{}{}",
        row("<hook_prompt hook_run_id=\"stop:7\">automatic feedback</hook_prompt>"),
        row(&"x".repeat(99993)),
        row("Keep the second decision.")
    ));
    let args = ["vault", "capture", "a1b2c3d4"];
    mesa(&live, &args, &[]);
    let first = live.read("capture-input");
    assert!(first.contains("xxxxxxxxxx") && !first.contains("automatic feedback"));
    mesa(&live, &args, &[]);
    let next = live.read("capture-input");
    assert!(next.contains("Keep the second decision.") && !next.contains("xxxxxxxxxx"));
    common::bots::refused(&live, &args, &[]);
}
