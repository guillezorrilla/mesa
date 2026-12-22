//! A session to share: a conversation with keys planted wherever a share takes text from.

use super::Live;

pub const ID: &str = "sharecov";
const CONVERSATION: &str = "3c1b2f0a-27a4-4f4e-9d1e-5f0c6a529e11";
/// Invented keys, in the shapes the Guardrail knows; the last is the profile's own.
pub const KEYS: [&str; 5] = [
    "ghp_a1b2c3d4e5a1b2c3d4e5a1b2c3d4e5a1b2c3d4",
    "sk-ant-lanterncovelanterncove1234",
    "AKIALANTERNCOVE12345",
    "xoxb-5566778899-lanterncove",
    "lantern-own-key-77",
];

pub fn no_key_in(what: &str, text: &str) {
    for key in KEYS.iter().chain(&["cove-env-value"]) {
        assert!(!text.contains(key), "{what} holds {key}: {text}");
        assert!(
            !text.contains(&key[..12.min(key.len())]),
            "{what} holds the start of {key}"
        );
    }
}

/// Session ID on lantern-cove: three turns, a step, and a diff of three files.
pub fn conversation(live: &Live) {
    let [github, anthropic, aws, slack, own] = KEYS;
    let config = live.read(".mesa/default/config.yaml");
    let config = config.replace("keys: {}\n", "");
    live.write(
        ".mesa/default/config.yaml",
        &format!("{config}\nkeys:\n  typesafe: {own}\n"),
    );
    let home = live.home.display();
    let user = |text: &str| {
        serde_json::json!({"type": "user", "timestamp": "2026-01-01T10:00:00.000Z",
            "message": {"role": "user", "content": text}})
    };
    let agent = |content: serde_json::Value| {
        serde_json::json!({"type": "assistant", "timestamp": "2026-01-01T10:01:00.000Z",
            "message": {"role": "assistant", "content": content}})
    };
    let text = |text: &str| agent(serde_json::json!([{"type": "text", "text": text}]));
    // Mesa cuts a step's line at 160 characters: this key is cut through.
    let long = format!("echo {} {github}", "tide ".repeat(29));
    let lines = [
        user(&format!("Light the lantern in {home}/code/lantern-cove")),
        agent(serde_json::json!([
            {"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": format!("light --with {aws}")}},
            {"type": "tool_use", "id": "t2", "name": "Bash", "input": {"command": long}}
        ])),
        serde_json::json!({"type": "user", "message": {"role": "user", "content": [
            {"type": "tool_result", "tool_use_id": "t1", "content": format!("printed {slack}")},
            {"type": "tool_result", "tool_use_id": "t2", "content": "ok"}
        ]}}),
        text("It is lit."),
        user(&format!("Use {anthropic} and {own}")),
        text(&format!("I used {slack}.")),
        user("Thanks"),
        text("Any time."),
    ];
    let lines: Vec<String> = lines.iter().map(ToString::to_string).collect();
    live.write(
        &format!(".claude/projects/-lantern/{CONVERSATION}.jsonl"),
        &format!("{}\n", lines.join("\n")),
    );
    live.session(
        ID,
        serde_json::json!({"agentSessionId": CONVERSATION, "name": "Light the cove"}),
    );
    live.write("code/lantern-cove/lamp.toml", "lit = true\n");
    live.write("code/lantern-cove/keys.txt", &format!("{github}\n{aws}\n"));
    live.write("code/lantern-cove/.env.local", "COVE=cove-env-value\n");
}
