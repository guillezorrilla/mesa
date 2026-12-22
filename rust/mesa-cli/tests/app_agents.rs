//! The app cases of `mesa agents` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn agents_help() {
    case("agents-help", &["agents", "--help"], 0);
}

#[test]
fn agents_json() {
    case("agents-json", &["agents", "--json"], 0);
}

fn models(live: &Live) -> Value {
    live.json(&["agents", "models", "--json"], &[])["data"].clone()
}

fn ids(list: &Value) -> Vec<&str> {
    let rows = list["models"].as_array().unwrap();
    rows.iter().map(|m| m["id"].as_str().unwrap()).collect()
}

#[test]
fn agents_models_are_what_each_agent_says_it_offers() {
    let live = Live::new();
    // An invented Claude Code that lists its models when asked, and only then.
    live.tool(
        "claude",
        r#"case "$*" in *--safe-mode*) ;; *) exit 9 ;; esac
read -r ask
case "$ask" in *'"subtype":"initialize"'*) ;; *) exit 9 ;; esac
echo 'not json'
echo '{"type":"control_response","response":{"subtype":"success","request_id":"models","response":{"models":[{"value":"default","resolvedModel":"claude-opus-9-1"},{"value":"opus","resolvedModel":"claude-opus-9-1","displayName":"Opus 9.1","description":"For hard work"},{"value":"sonnet","resolvedModel":"claude-sonnet-9-1","displayName":"Sonnet 9.1","description":"Quick"},{"value":"claude-opus-9","resolvedModel":"claude-opus-9","displayName":"Opus 9"}]}}}'
"#,
    );
    let model = |slug: &str| json!({"slug": slug, "display_name": slug, "visibility": "list", "priority": 1});
    let bundled = json!({"models": [model("gpt-9-tern")]});
    live.tool(
        "codex",
        &format!("[ \"$*\" = 'debug models --bundled' ] && echo '{bundled}'\n"),
    );
    let first = models(&live);
    assert!(first["antigravity"].is_null(), "it is not installed");
    assert_eq!(ids(&first["claude"]), ["opus", "sonnet"]);
    assert_eq!(first["claude"]["default"], "opus");
    assert_eq!(first["claude"]["models"][0]["name"], "Opus 9.1");
    assert_eq!(first["claude"]["models"][0]["context"], 1_000_000);
    assert_eq!(ids(&first["codex"]), ["gpt-9-tern"]);

    // The account's own catalogue beats the bundled one, and each agent's set model is its default.
    let cache = json!({"models": [model("gpt-9-gull"), model("gpt-9-plover")]});
    live.write(".codex/models_cache.json", &cache.to_string());
    live.write(".codex/config.toml", "model = \"gpt-9-plover\"\n");
    live.write(".claude/settings.json", r#"{"model":"sonnet"}"#);
    let set = models(&live);
    assert_eq!(ids(&set["codex"]), ["gpt-9-gull", "gpt-9-plover"]);
    assert_eq!(set["codex"]["default"], "gpt-9-plover");
    assert_eq!(set["claude"]["default"], "sonnet");

    // An installed Antigravity lists each model at each thinking level: one row a model here.
    let printed = "gemini-neon-low\tGemini Neon (Low)\ngemini-neon-high\tGemini Neon (High)\ngemini-argon-low\tGemini Argon (Low)\n";
    live.tool(
        "agy",
        &format!("[ \"$*\" = models ] && printf '{printed}'\n"),
    );
    live.write(
        ".gemini/antigravity-cli/settings.json",
        r#"{"model":"Gemini Argon (Low)"}"#,
    );
    let said = models(&live);
    assert_eq!(ids(&said["antigravity"]), ["gemini-neon", "gemini-argon"]);
    assert_eq!(said["antigravity"]["models"][0]["name"], "Gemini Neon");
    assert_eq!(said["antigravity"]["default"], "gemini-argon");
}

#[test]
fn agents_models_has_a_list_when_no_agent_answers() {
    let live = Live::new();
    live.tool("claude", "exit 1");
    live.tool("codex", "exit 1");
    let said = models(&live);
    assert_eq!(ids(&said["claude"]), ["opus", "fable", "sonnet", "haiku"]);
    assert_eq!(said["claude"]["models"][0]["name"], "Opus");
    assert_eq!(ids(&said["codex"]), Vec::<&str>::new());
}
