//! The app cases of `mesa show` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn example_030_show() {
    case("example-030-show", &["show", "b2c3d4e5", "--json"], 3);
}

#[test]
fn example_047_show() {
    case(
        "example-047-show",
        &["show", "$MESA_SESSION_ID", "--json"],
        3,
    );
}

#[test]
fn show_foreign_json() {
    case("show-foreign-json", &["show", "ext-4242", "--json"], 3);
}

#[test]
fn show_help() {
    case("show-help", &["show", "--help"], 0);
}

#[test]
fn show_malformed() {
    case("show-malformed", &["show", "NOPE"], 3);
}

#[test]
fn show_missing_json() {
    case("show-missing-json", &["show", "--json"], 2);
}

#[test]
fn show_missing() {
    case("show-missing", &["show"], 2);
}

#[test]
fn only_stale_instructions_offer_a_hook_update() {
    let live = common::Live::new();
    live.session("ab12cd34", serde_json::json!({}));
    let instructions = || {
        live.json(&["show", "--full", "ab12cd34", "--json"], &[])["data"]["instructions"].clone()
    };
    assert_eq!(instructions()["fix"], "hooks install");
    live.write(
        ".claude/settings.json",
        &serde_json::json!({"hooks": {"SessionStart": [{"hooks": [{
            "type": "command",
            "command": "[ -z \"$MESA_SESSION_ID\" ] || /old/mesa hook claude 2>/dev/null || true"
        }]}]}})
        .to_string(),
    );
    assert_eq!(instructions()["fix"], "hooks update");
    for event in ["SessionIdentityChanged", "SessionIdentityAmbiguous"] {
        live.write(
            ".mesa/default/sessions/events/ab12cd34.jsonl",
            &serde_json::json!({"event":event, "at":"2026-01-01T10:00:01.000Z"}).to_string(),
        );
        let conflict = instructions();
        assert_eq!(conflict["state"], "conflicting");
        assert!(conflict.get("fix").is_none(), "{conflict}");
    }
}

/// Claude Code writes assistant lines of its own, model `<synthetic>` and no tokens, after a
/// reply: they are not replies, so the reading stays the last real one's.
#[test]
fn lines_claude_code_writes_itself_keep_the_context_reading() {
    let live = common::Live::new();
    let asid = "c0ffee00-0000-4000-8000-000000000002";
    live.session("ab12cd34", serde_json::json!({"agentSessionId": asid}));
    let line = |model: &str, tokens: u64, at: &str| {
        serde_json::json!({"type": "assistant", "isSidechain": false, "timestamp": at,
            "message": {"model": model, "usage": {"input_tokens": 0, "cache_creation_input_tokens": 0,
                "cache_read_input_tokens": tokens}}})
        .to_string()
    };
    let reply = line("claude-opus-5-6", 250_000, "2026-01-01T10:01:00.000Z");
    let own = line("<synthetic>", 0, "2026-01-01T10:02:00.000Z");
    let compacted = r#"{"type":"system","subtype":"compact_boundary"}"#;
    let context = |lines: &[&str]| {
        live.write(
            &format!(".claude/projects/-lantern/{asid}.jsonl"),
            &(lines.join("\n") + "\n"),
        );
        live.json(&["show", "ab12cd34", "--json"], &[])["data"]["context"].clone()
    };
    let read = context(&[&reply, &own, &own]);
    assert_eq!(
        (&read["used"], &read["model"], &read["at"]),
        (
            &serde_json::json!(25),
            &serde_json::json!("claude-opus-5-6"),
            &serde_json::json!("2026-01-01T10:01:00.000Z")
        ),
        "{read}"
    );
    assert!(context(&[&reply, compacted, &own]).is_null());
}
