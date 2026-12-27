//! Jev qualification and advice on an invented session, using a local TypeSafe stand-in.

use crate::common::{Live, http};
use serde_json::json;

fn with_jev() -> Live {
    let live = Live::new();
    live.local_network();
    live.write("keychain/mesa-default-decisions.typesafe", "invented");
    live.json(&["decisions", "use", "jev", "--json"], &[]);
    live.session(
        "tidesess",
        json!({"agentSessionId": NATIVE, "goal": "lighthouse"}),
    );
    live.write(
        "vault/projects/lantern-cove/light.md",
        "# Lighthouse\n\nUse the lighthouse.\n",
    );
    live
}

const NATIVE: &str = "c0ffee00-0000-4000-8000-000000000001";

fn prompt(live: &Live) -> String {
    let payload = json!({"session_id": NATIVE, "hook_event_name": "UserPromptSubmit", "prompt": "lighthouse"});
    let env = [("MESA_SESSION_ID", "tidesess")];
    let (code, out, err) = live.run(&["hook", "claude"], &payload.to_string(), &env);
    assert_eq!(code, Some(0), "{out}{err}");
    out
}

#[test]
fn jev_status_uses_the_new_measurements_and_respects_the_experimental_switch() {
    let live = with_jev();
    let status = ["decisions", "status", "--session", "tidesess", "--json"];
    let on = live.json(&status, &[]);
    let sites = &on["data"]["sites"];
    assert_eq!(sites[0]["site"], "relevance");
    assert_eq!(sites[0]["mode"], "automatic");
    assert_eq!(sites[0]["experimental"], true);
    assert_eq!(sites[0]["acceptAt"], 0.813);
    assert_eq!(
        sites[0]["measured"],
        json!({"quality": {"n": 30, "accepted": 27, "right": 27}})
    );
    assert_eq!(sites[1]["acceptAt"], 0.6);
    assert_eq!(sites[2]["acceptAt"], 0.8);
    live.json(
        &["config", "set", "decisions.experimental", "false", "--json"],
        &[],
    );
    assert_eq!(
        live.json(&status, &[])["data"]["sites"][0]["mode"],
        "on-demand"
    );
    let prepared = live.json(
        &["decisions", "prepare", "--session", "tidesess", "--json"],
        &[],
    );
    assert_eq!(prepared["data"]["prepared"], false);
    assert!(
        prepared["data"]["reason"]
            .as_str()
            .unwrap()
            .contains("automatic relevance")
    );
    prompt(&live);
    assert!(!live.home.join(".mesa/default/decision-log").exists());
}

#[test]
fn jev_advice_is_experimental_only_when_automatic_even_for_a_ready_answer() {
    let live = with_jev();
    let base = http::serve(&live, |_| {
        let note = "note:projects/lantern-cove/light.md";
        let answer = json!({"type": "choice", "choice": note, "confidence": 1.0,
            "probabilities": {(note): 1.0, "none": 0.0}});
        let body = json!({"model": "jev-1.16.0", "answers": {"source": answer}});
        Some((200, String::new(), body.to_string().into_bytes()))
    });
    let prepared = live.json(
        &["decisions", "prepare", "--session", "tidesess", "--json"],
        &[("MESA_TEST_BASE_URL", &base)],
    );
    assert_eq!(prepared["data"]["prepared"], true, "{prepared}");
    let context = live.json(
        &["decisions", "context", "--session", "tidesess", "--json"],
        &[],
    );
    let answer = &context["data"]["evaluation"];
    assert_eq!(answer["cached"], true, "{context}");
    assert!(answer.get("experimental").is_none(), "{context}");
    let words = prompt(&live);
    assert!(words.contains("automatic, experimental"), "{words}");
}
