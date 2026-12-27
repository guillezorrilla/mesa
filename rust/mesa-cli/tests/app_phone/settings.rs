//! Phone model and effort calls through the listener and a fixture host.

use crate::common::{
    Live,
    phone::{self, Phone},
};
use serde_json::{Value, json};
use std::io::Write;

const ID: &str = "tide1234";

fn confirmed(response: Value) -> Value {
    json!({"event":{"type":"control_response","response":{"subtype":"success","response":response}}})
}

fn acp(model: &str, effort: &str) -> Value {
    let top = if model == "gemini-neon" {
        "high"
    } else {
        "deep"
    };
    confirmed(json!({
        "model":model,"effort":effort,
        "models":[{"value":"gemini-neon","name":"Neon"},{"value":"gemini-argon","name":"Argon"}],
        "efforts":[{"value":"low"},{"value":top}]
    }))
}

/// Stand in for the host behind sessions model. Codex keeps the request for the next turn,
/// Antigravity replies with its new choices, Claude confirms effort in a synthetic reply.
fn host(live: &Live, agent: &'static str, initial: Value) -> std::thread::JoinHandle<()> {
    let journal = format!(".mesa/default/sessions/journals/{ID}.jsonl");
    live.write(&journal, &format!("{initial}\n"));
    let listener = phone::host(live, ID);
    let mut log = std::fs::OpenOptions::new()
        .append(true)
        .open(live.home.join(journal))
        .unwrap();
    std::thread::spawn(move || {
        for key in ["model", "effort"] {
            let (mut socket, ask) = phone::request(&listener);
            assert_eq!(ask["type"], "model");
            assert!(ask[key].is_string(), "{ask}");
            let reply = match (agent, key) {
                ("codex", _) => json!({"sent":ask}),
                ("antigravity", "model") => acp(ask["model"].as_str().unwrap(), "low"),
                ("antigravity", _) => acp("gemini-argon", ask["effort"].as_str().unwrap()),
                (_, "model") => confirmed(json!({"model":ask["model"]})),
                _ => json!({"event":{"type":"assistant","message":{"model":"<synthetic>",
                    "content":format!("Set effort level to {}", ask["effort"].as_str().unwrap())}}}),
            };
            writeln!(log, "{reply}").unwrap();
            writeln!(socket, "{}", json!({"ok":true})).unwrap();
        }
    })
}

#[test]
fn phone_changes_only_the_running_agents_model_and_effort() {
    let codex = json!({"event":{"id":"model/list#1","result":{"data":[
        {"id":"gpt-9-tern","displayName":"Tern","supportedReasoningEfforts":[{"reasoningEffort":"low"}]},
        {"id":"gpt-9-gull","displayName":"Gull","defaultReasoningEffort":"high",
        "supportedReasoningEfforts":[{"reasoningEffort":"high"},{"reasoningEffort":"max"}]}
    ]}}});
    for (agent, initial, first, next, level) in [
        ("codex", codex, "gpt-9-tern", "gpt-9-gull", "max"),
        (
            "antigravity",
            acp("gemini-neon", "low"),
            "gemini-neon",
            "gemini-argon",
            "deep",
        ),
        (
            "claude",
            confirmed(json!({"model":"sonnet"})),
            "sonnet",
            "opus",
            "xhigh",
        ),
    ] {
        let live = Live::new();
        live.tool("claude", "echo '[]'");
        live.tool(
            "tmux",
            r#"case "$*" in
  *list-windows*) printf 'mesa\t0\t@tide1234\t123\tmesa\t/\t1\t0\t\t\tlatest\n' ;;
esac"#,
        );
        live.session(
            ID,
            json!({"agent":agent,"view":"structured","model":first,"effort":"low"}),
        );
        let host = host(&live, agent, initial);
        let mut phone = Phone::connect(&live);
        let detail = phone.call(json!({"method":"session","id":ID}));
        assert_eq!(detail["settings"], true, "{detail}");
        let read = json!({"method":"settings","id":ID});
        let before = phone.call(read.clone());
        assert_eq!(before["agent"], agent);
        assert_eq!(before["model"], first);
        assert!(before.get("modes").is_none());
        assert!(before["models"].as_array().unwrap().contains(&json!(next)));
        let stale = phone.response(json!({"method":"set-settings","id":ID,"model":"gone"}));
        assert!(
            stale["error"]
                .as_str()
                .unwrap()
                .contains("no longer available")
        );
        if agent != "claude" {
            assert!(
                !before["efforts"]
                    .as_array()
                    .unwrap()
                    .contains(&json!(level))
            );
            assert!(before["modelLabels"][next].is_string());
            let early = phone.response(json!({"method":"set-settings","id":ID,"effort":level}));
            assert_eq!(early["error"], stale["error"]);
        }
        let model = phone.call(json!({"method":"set-settings","id":ID,"model":next}));
        assert_eq!(model["model"], next, "{model}");
        assert!(
            model["efforts"].as_array().unwrap().contains(&json!(level)),
            "{model}"
        );
        if agent == "codex" {
            assert_eq!(model["effort"], "high", "the new model's default");
        }
        let after = phone.call(json!({"method":"set-settings","id":ID,"effort":level}));
        assert_eq!(after["effort"], level, "{after}");
        assert_eq!(after, phone.call(read));
        host.join().unwrap();
    }
}
