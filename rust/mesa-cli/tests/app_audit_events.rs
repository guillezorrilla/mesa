//! The app cases of the Audit log's events: the managed config, what the rules refuse, and shares.
#![cfg(debug_assertions)]

#[allow(dead_code)]
mod common;

use common::Live;
use common::audit::{lines, text_in};
use common::share::{self, Store};
use serde_json::{Value, json};

/// The profile's events as an export has them, without the log's own.
fn events(live: &Live) -> Vec<Value> {
    let out = live.root.join("out");
    live.json(
        &["audit", "export", "--to", out.to_str().unwrap(), "--json"],
        &[],
    );
    let all = lines(&text_in(&out)).into_iter();
    all.filter(|l| l["kind"] == "event" && !l["action"].as_str().unwrap().starts_with("log."))
        .collect()
}

fn tick(live: &Live) -> Value {
    live.said(&["automations", "tick", "--json"], "", &[])
}

#[test]
fn the_companys_rules_are_seen_to_come_change_break_and_go() {
    let live = Live::new();
    tick(&live);
    assert!(events(&live).is_empty());
    let secret = "tide-client-secret";
    let sign_in = json!({"provider": "oidc", "issuer": "https://id.larkfield.example", "clientId": "mesa", "clientSecret": secret});
    live.managed(json!({"signIn": sign_in, "feedback": false}));
    tick(&live);
    tick(&live);
    live.managed(json!({"signIn": sign_in, "feedback": true, "installs": false}));
    tick(&live);
    live.managed(json!({"instals": false}));
    assert_eq!(tick(&live)["error"]["code"], "managed_invalid");
    tick(&live);
    live.managed(json!({"signIn": sign_in, "feedback": true, "installs": false}));
    tick(&live);
    std::fs::remove_file(live.managed_file()).unwrap();
    tick(&live);
    let all = events(&live);
    let told: Vec<&str> = all.iter().map(|e| e["action"].as_str().unwrap()).collect();
    let order = [
        "config.read",
        "config.changed",
        "config.invalid",
        "config.read",
        "config.removed",
    ];
    assert_eq!(told, order);
    assert_eq!(
        all[1]["data"],
        json!({"added": ["installs"], "changed": ["feedback"], "removed": []})
    );
    assert_eq!(
        (&all[2]["result"], &all[2]["reason"]),
        (&json!("failed"), &json!("managed_invalid"))
    );
    let keys = all[0]["data"]["keys"].to_string();
    assert!(
        keys.contains("signIn.clientSecret") && keys.contains("feedback"),
        "{keys}"
    );
    let kept = live.read(".mesa/default/audit/events.jsonl");
    assert!(!kept.contains(secret) && !text_in(&live.root.join("out")).contains(secret));
}

#[test]
fn what_the_rules_refuse_is_told_once_with_its_key_and_no_words_of_anyones() {
    let live = Live::new();
    live.managed(json!({"agents": {"allowed": ["claude"], "claude": {"skipPermissions": false}}, "feedback": false, "sources": {"allowed": []}, "installs": false}));
    let goal = "the lantern room is flooded";
    live.said(
        &[
            "open",
            "lantern-cove",
            "--agent",
            "codex",
            "--goal",
            goal,
            "--json",
        ],
        "",
        &[],
    );
    for _ in 0..3 {
        live.said(&["feedback", goal, "--json"], "", &[]);
    }
    live.said(
        &[
            "config",
            "set",
            "agents.claude.skipPermissions",
            "true",
            "--json",
        ],
        "",
        &[],
    );
    let all = events(&live);
    let told: Vec<Value> = all
        .iter()
        .map(|e| {
            json!([
                e["action"],
                e["target"],
                e["reason"],
                e["result"],
                e["data"]["command"]
            ])
        })
        .collect();
    assert_eq!(
        told,
        [
            json!([
                "agent.refused",
                "codex",
                "agents.allowed",
                "refused",
                "open"
            ]),
            json!([
                "action.refused",
                "feedback",
                "feedback",
                "refused",
                "feedback"
            ]),
            json!([
                "agent.refused",
                "config set",
                "agents.claude.skipPermissions",
                "refused",
                "config set"
            ]),
        ]
    );
    assert_eq!(all[0]["project"], "lantern-cove");
    assert!(!text_in(&live.root.join("out")).contains("lantern room"));
}

#[test]
fn a_share_is_told_with_its_kind_and_never_its_link_or_key() {
    let live = Live::new();
    let store = Store::new(&live);
    share::conversation(&live);
    let made = store.shared(&live, &[]);
    let env = store.env();
    live.json(&["share", "update", share::ID, "--yes", "--json"], &env);
    live.json(&["share", "remove", share::ID, "--json"], &env);
    let all = events(&live);
    let told: Vec<&str> = all.iter().map(|e| e["action"].as_str().unwrap()).collect();
    assert_eq!(told, ["share.made", "share.updated", "share.removed"]);
    assert_eq!(
        (
            &all[0]["target"],
            &all[0]["data"]["store"],
            &all[0]["data"]["audience"]
        ),
        (&json!(share::ID), &json!("mesa"), &json!("link"))
    );
    assert!(all[0]["data"]["turns"].as_u64().unwrap() > 0, "{}", all[0]);
    let kinds = all.iter().map(|e| e["data"]["audience"].as_str().unwrap());
    assert!(kinds.eq(["link"; 3]), "{all:?}");
    let text = text_in(&live.root.join("out"));
    let (_, key) = made["url"].as_str().unwrap().split_once('#').unwrap();
    for secret in [key, made["id"].as_str().unwrap(), "Light the cove"] {
        assert!(!text.contains(secret), "{secret}: {text}");
    }
}
