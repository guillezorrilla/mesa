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

#[test]
fn phone_restarts_only_an_idle_terminal_on_an_offered_model() {
    let live = Live::new();
    let thread = "01a27c19-5f92-7100-adb6-05484cabc3f9";
    live.tool(
        "codex",
        r#"if [ "$1" = "--version" ]; then
  if [ -f "$HOME/during-probe" ]; then
    cat "$HOME/during-probe" > "$HOME/.mesa/default/sessions/events/tide1234.jsonl"
  fi
  echo "codex 1.0"; exit 0
fi
printf '%s\n' "$@" > "$HOME/argv"; exec sleep 60"#,
    );
    live.write(".codex/models_cache.json",r#"{"models":[{"slug":"gpt-9-tern","visibility":"list"},{"slug":"gpt-9-gull","visibility":"list","display_name":"Gull"}]}"#);
    let window = live.window("exec sleep 60");
    assert!(
        live.tmux(&[
            "-L",
            "mesa-default",
            "set-option",
            "-g",
            "remain-on-exit",
            "on"
        ])
        .status
        .success()
    );
    let mut record = json!({"agent":"codex","agentSessionId":thread,"model":"gpt-9-tern","effort":"xhigh",
        "tmux":{"socket":"mesa","session":"mesa","window":window}});
    live.session(ID, record.clone());
    let empty = live.said(
        &[
            "sessions",
            "model",
            ID,
            "gpt-9-gull",
            "--restart-since=2026-01-01T10:00:00.000Z",
            "--json",
        ],
        "",
        &[],
    );
    assert!(
        empty["error"]["message"]
            .as_str()
            .is_some_and(|why| why.contains("no live Terminal conversation")),
        "{empty}"
    );
    record["goal"] = json!("Check the tide tables");
    live.session(ID, record.clone());
    let mut phone = Phone::connect(&live);
    let detail = phone.call(json!({"method":"session","id":ID,"replies":5}));
    assert_eq!(detail["terminalModel"], true, "{detail}");
    assert!(detail.get("settings").is_none());
    let read = phone.call(json!({"method":"settings","id":ID}));
    assert_eq!(read["modelLabels"]["gpt-9-gull"], "Gull");
    assert_eq!(read["efforts"], json!([]));
    let change = json!({"method":"restart-model","id":ID,"model":"gpt-9-gull","since":"2026-01-01T10:00:00.000Z"});
    for refused in [
        json!({"method":"set-settings","id":ID,"model":"gpt-9-gull"}),
        json!({"method":"restart-model","id":ID,"model":"gone","since":detail["row"]["since"]}),
    ] {
        assert!(phone.response(refused)["error"].is_string());
    }
    record["lastState"] =
        json!({"state":"working","confidence":1,"at":"2026-01-01T10:00:00.000Z","source":"hook"});
    live.session(ID, record.clone());
    assert!(phone.response(change.clone())["error"].is_string());
    assert!(!live.home.join("argv").exists());
    record["lastState"]["state"] = json!("idle");
    live.session(ID, record);
    let mut stale = change.clone();
    stale["since"] = json!("2026-01-01T09:00:00.000Z");
    assert!(phone.response(stale)["error"].is_string());
    let events = format!(".mesa/default/sessions/events/{ID}.jsonl");
    for event in ["SessionIdentityAmbiguous", "SessionIdentityChanged"] {
        live.write(
            &events,
            &json!({"event":event,"at":"2026-01-01T10:00:01.000Z"}).to_string(),
        );
        assert!(phone.response(change.clone())["error"].is_string());
    }
    live.write(&events, "");
    live.write(
        "during-probe",
        r#"{"event":"UserPromptSubmit","at":"2026-01-01T10:00:02.000Z"}"#,
    );
    let refused = phone.response(change.clone());
    assert!(
        refused["error"]
            .as_str()
            .is_some_and(|s| s.contains("new activity")),
        "{refused}"
    );
    assert!(!live.home.join("argv").exists());
    live.write("during-probe", "");
    live.write(&events, "");
    let changed = phone.call(change.clone());
    assert!(phone.response(change)["error"].is_string());
    assert_eq!(changed["model"], "gpt-9-gull", "{changed}");
    let argv = crate::common::bots::once(&live, "argv", thread);
    assert!(!argv.contains("xhigh"), "{argv}");
    assert!(
        argv.contains("-m\ngpt-9-gull\n") && argv.contains(&format!("resume\n{thread}")),
        "{argv}"
    );
}
