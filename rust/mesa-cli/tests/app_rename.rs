//! The app cases of `mesa rename` (tests/cases), each run by tests/common.

use crate::common;

use common::{Live, case};

#[test]
fn rename_help() {
    case("rename-help", &["rename", "--help"], 0);
}

#[test]
fn rename_json() {
    case("rename-json", &["rename", "b2c3d4e5", "--json"], 2);
}

/// `rename <session> --auto`: one Haiku ask through `claude -p --model haiku` (a scripted
/// claude here; the CLI holds the API, not Mesa) over the session's goal, its reply kept as the
/// agentName with a receipt, and not asked again.
#[test]
fn rename_auto_asks_haiku_for_a_name() {
    let live = Live::new();
    live.tool(
        "claude",
        "printf '%s|' \"$@\" \"[$MESA_SESSION_ID]\" >> \"$HOME/asked-args\"\ncat > \"$HOME/asked\"\necho 'Fix Login Redirect'\n",
    );
    let id = "ab12cd34";
    live.session(
        id,
        serde_json::json!({"goal": "the login page sends people back to /home"}),
    );
    let named = live.json(
        &["rename", id, "--auto", "--json"],
        &[("MESA_SESSION_ID", id)],
    );
    assert_eq!(named["data"]["agentName"], "fix-login-redirect", "{named}");
    let receipt = named["data"]["receipt"]["path"].as_str().unwrap();
    assert!(
        live.read(&format!("vault/{receipt}"))
            .contains("Named session ab12cd34 fix-login-redirect")
    );
    assert_eq!(
        live.read("asked-args"),
        "-p|--model|haiku|--no-session-persistence|--setting-sources||--strict-mcp-config|--tools||[]|"
    );
    let asked = live.read("asked");
    assert!(asked.starts_with("Name a coding session"), "{asked}");
    assert!(
        asked.ends_with("<message>\nthe login page sends people back to /home\n</message>"),
        "{asked}"
    );
    // Named once: a second call asks nothing.
    let again = live.json(&["rename", id, "--auto", "--json"], &[]);
    assert_eq!(again["data"]["receipt"], serde_json::Value::Null);
    assert_eq!(live.read("asked-args").matches("haiku").count(), 1);
}

/// `sessions.autoName` off, by the person or the company: nothing is asked, and no message leaves.
#[test]
fn rename_auto_asks_nothing_when_naming_is_off() {
    let live = Live::new();
    live.tool(
        "claude",
        "touch \"$HOME/asked\"\necho 'Fix Login Redirect'\n",
    );
    let id = "ab12cd34";
    live.session(id, serde_json::json!({"goal": "the login page"}));
    let auto = ["rename", id, "--auto", "--json"];
    let set = ["config", "set", "sessions.autoName", "false", "--json"];
    assert_eq!(live.json(&set, &[])["data"]["value"], false);
    let said = live.said(&auto, "", &[]);
    assert_eq!(said["error"]["code"], "usage", "{said}");
    let set = ["config", "set", "sessions.autoName", "true", "--json"];
    live.json(&set, &[]);
    live.managed(serde_json::json!({"sessions": {"autoName": false}}));
    let said = live.said(&auto, "", &[]);
    assert_eq!(said["error"]["code"], "managed_blocked", "{said}");
    assert!(!live.home.join("asked").exists());
    // Given back, it names again.
    live.managed(serde_json::json!({"sessions": {"autoName": true}}));
    let said = live.json(&auto, &[]);
    assert_eq!(said["data"]["agentName"], "fix-login-redirect", "{said}");
}

/// A Codex or Antigravity session is named by its own agent, never Claude.
#[test]
fn rename_auto_uses_the_sessions_agent() {
    let live = Live::new();
    live.tool(
        "claude",
        "touch \"$HOME/called-claude\"\necho 'Wrong Agent'\n",
    );
    live.write(
        ".codex/models_cache.json",
        &serde_json::json!({"models": [
            {"slug": "gpt-6.1-sol", "priority": 1, "visibility": "list", "description": "Workhorse.", "upgrade": null},
            {"slug": "gpt-6-luna", "priority": 4, "visibility": "list", "description": "Fast and affordable.", "upgrade": null}
        ]})
        .to_string(),
    );
    live.tool(
        "codex",
        "printf '%s|' \"$@\" > \"$HOME/codex-args\"\ncat > \"$HOME/codex-prompt\"\necho 'Add Csv Export'\n",
    );
    live.tool(
        "agy",
        "printf '%s|' \"$@\" > \"$HOME/agy-args\"\nprintf '%s\\n' '{\"conversation_id\":\"0123abcd-0000-4000-8000-00000000000a\",\"status\":\"SUCCESS\",\"response\":\"fix-tide-chart\\n\",\"duration_seconds\":1.2}'\n",
    );

    live.session(
        "cd12ef34",
        serde_json::json!({"agent": "codex", "goal": "export rows to csv"}),
    );
    let named = live.json(&["rename", "cd12ef34", "--auto", "--json"], &[]);
    assert_eq!(named["data"]["agentName"], "add-csv-export", "{named}");
    let codex_args = live.read("codex-args");
    assert!(codex_args.contains("|-m|gpt-6-luna|"), "{codex_args}");
    assert!(
        codex_args.contains("|model_reasoning_effort=\"low\"|"),
        "{codex_args}"
    );
    assert!(live.read("codex-prompt").contains("export rows to csv"));
    assert!(!live.home.join("called-claude").exists());

    // Antigravity session named from its own transcript, through agy.
    let conv = "0123abcd-0000-4000-8000-00000000000a";
    live.write(
        &format!(
            ".gemini/antigravity-cli/brain/{conv}/.system_generated/logs/transcript_full.jsonl"
        ),
        &format!(
            "{}\n",
            serde_json::json!({
                "step_index": 0,
                "source": "USER_EXPLICIT",
                "type": "USER_INPUT",
                "created_at": "2026-12-25T10:00:00Z",
                "content": "<USER_REQUEST>\nFix the broken tide chart\n</USER_REQUEST>"
            })
        ),
    );
    live.session(
        "ag12ef34",
        serde_json::json!({"agent": "antigravity", "agentSessionId": conv}),
    );
    let named = live.json(&["rename", "ag12ef34", "--auto", "--json"], &[]);
    assert_eq!(named["data"]["agentName"], "fix-tide-chart", "{named}");
    let agy_args = live.read("agy-args");
    assert!(agy_args.contains("Fix the broken tide chart"), "{agy_args}");
    assert!(agy_args.contains("|--effort|low|"), "{agy_args}");
    assert!(agy_args.contains("|--output-format|json|"), "{agy_args}");
    assert!(agy_args.contains("request-review"), "{agy_args}");
    assert!(!live.home.join("called-claude").exists());
}

/// Missing binary, out-of-tokens failure, or company policy: falls back to the next allowed agent.
/// A successful `none` answer does not fall back to another agent.
#[test]
fn rename_auto_falls_back_when_an_agent_is_missing_or_fails() {
    // 1. Claude not installed -> falls back to Codex.
    let live = Live::new();
    live.tool("codex", "cat > /dev/null\necho 'Fix Auth Token'\n");
    live.session(
        "aa11bb22",
        serde_json::json!({"goal": "fix auth token refresh"}),
    );
    let named = live.json(&["rename", "aa11bb22", "--auto", "--json"], &[]);
    assert_eq!(named["data"]["agentName"], "fix-auth-token", "{named}");

    // 2. Claude fails (e.g. out of tokens), Codex fails -> falls back to Antigravity.
    let live = Live::new();
    live.tool(
        "claude",
        "cat > /dev/null\necho 'rate limit exceeded' >&2\nexit 1\n",
    );
    live.tool(
        "codex",
        "cat > /dev/null\necho 'usage limit reached' >&2\nexit 1\n",
    );
    live.tool(
        "agy",
        "echo '{\"conversation_id\":\"0123abcd-0000-4000-8000-00000000000a\",\"status\":\"SUCCESS\",\"response\":\"add-dark-mode\",\"duration_seconds\":0.8}'\n",
    );
    live.session(
        "cc33dd44",
        serde_json::json!({"goal": "add dark mode toggle"}),
    );
    let named = live.json(&["rename", "cc33dd44", "--auto", "--json"], &[]);
    assert_eq!(named["data"]["agentName"], "add-dark-mode", "{named}");

    // 3. Managed agents.allowed = ["codex"] skips Claude without error and names via Codex.
    let live = Live::new();
    live.tool("claude", "touch \"$HOME/called-claude\"\necho 'Wrong'\n");
    live.tool("codex", "cat > /dev/null\necho 'Refactor Billing'\n");
    live.managed(serde_json::json!({"agents": {"allowed": ["codex"]}}));
    live.session(
        "ee55ff66",
        serde_json::json!({"goal": "refactor billing module"}),
    );
    let named = live.json(&["rename", "ee55ff66", "--auto", "--json"], &[]);
    assert_eq!(named["data"]["agentName"], "refactor-billing", "{named}");
    assert!(!live.home.join("called-claude").exists());

    // 4. When the session's agent succeeds and answers `none`, no fallback agent is called.
    let live = Live::new();
    live.tool("codex", "cat > /dev/null\necho 'none'\n");
    live.tool(
        "claude",
        "touch \"$HOME/called-claude\"\necho 'Fallback Name'\n",
    );
    live.session(
        "ff77aa88",
        serde_json::json!({"agent": "codex", "goal": "hello"}),
    );
    let named = live.json(&["rename", "ff77aa88", "--auto", "--json"], &[]);
    assert_eq!(
        named["data"]["agentName"],
        serde_json::Value::Null,
        "{named}"
    );
    assert!(!live.home.join("called-claude").exists());
}
