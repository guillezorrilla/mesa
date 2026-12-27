//! Jev qualification and advice on an invented session, using a local TypeSafe stand-in.

use crate::common::{Live, http};
use serde_json::{Value, json};

fn with_jev() -> Live {
    let live = Live::new();
    live.local_network();
    live.write("keychain/mesa-default-decisions.typesafe", "invented");
    live.json(&["decisions", "use", "jev", "--json"], &[]);
    live.session(
        "tidesess",
        json!({"agentSessionId": NATIVE, "goal": "harbour lighthouse"}),
    );
    live.write(
        "vault/projects/lantern-cove/light.md",
        "# Lighthouse\n\nUse the harbour lighthouse.\n",
    );
    live
}

const NATIVE: &str = "c0ffee00-0000-4000-8000-000000000001";

fn prompt(live: &Live) -> String {
    let payload = json!({"session_id": NATIVE, "hook_event_name": "UserPromptSubmit", "prompt": "harbour lighthouse"});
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
    let base = http::serve(&live, |request| {
        let sent: Value = serde_json::from_slice(&request.body).unwrap();
        let source = &sent["questions"]["source"];
        assert_eq!(
            source["instructions"],
            "Which candidate source is most relevant to the query?"
        );
        assert_eq!(
            source["criteria"]["none"],
            "No candidate is relevant to the query."
        );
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
    assert!(
        words.contains("light.md:") && words.contains("(modified "),
        "{words}"
    );
}

#[test]
fn jev_uses_the_calibrated_questions_and_counts_only_current_answers() {
    let live = with_jev();
    let base = http::serve(&live, |request| {
        let sent: Value = serde_json::from_slice(&request.body).unwrap();
        let questions = &sent["questions"];
        let answers = if let Some(next) = questions.get("next") {
            assert_eq!(
                next["instructions"],
                "Which candidate step should the session take next toward its goal?"
            );
            assert_eq!(
                next["criteria"]["defer"],
                "No candidate is clearly right: evidence is missing, every candidate repeats a failed attempt, or a human must decide."
            );
            json!({"next": {"type": "choice", "choice": "look", "confidence": 1.0, "probabilities": {"look": 1.0, "defer": 0.0}}})
        } else {
            assert_eq!(
                questions["supported"],
                json!({"type": "noul",
                "instructions": "The evidence supports the completion claim",
                "criteria": {
                    "true": "The evidence directly shows the claimed work is complete and verified.",
                    "false": "The evidence is missing, unrelated, stale, contradictory or only asserts success.",
                }})
            );
            json!({"supported": {"type": "noul", "noul": 1.0}})
        };
        let body = json!({"model": "jev-1.16.0", "answers": answers});
        Some((200, String::new(), body.to_string().into_bytes()))
    });
    let evaluate = ["decisions", "evaluate", "--session", "tidesess", "--json"];
    for request in [
        json!({"site": "next-step", "candidates": [{"id":"look", "step":"Look at the light"}]}),
        json!({"site": "evidence", "claim": "The light is on", "evidence":"I see the beam"}),
    ] {
        let said = live.said(
            &evaluate,
            &request.to_string(),
            &[("MESA_TEST_BASE_URL", &base)],
        );
        assert_eq!(said["data"]["evaluation"]["status"], "accepted", "{said}");
    }
    let file = ".mesa/default/sessions/decisions/tidesess.json";
    let mut session: Value = serde_json::from_str(&live.read(file)).unwrap();
    session["ready"][0]["evaluation"]["model"] = json!("jev-1.13.0");
    live.write(file, &session.to_string());
    let status = live.json(
        &["decisions", "status", "--session", "tidesess", "--json"],
        &[],
    );
    assert_eq!(status["data"]["ready"], 1);
}
