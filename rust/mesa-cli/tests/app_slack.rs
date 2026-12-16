//! `mesa slack` against the fake Slack of tests/common/slack.rs.
#![cfg(debug_assertions)]

// Only common::Live: the recorded cases' half of the harness goes unused here.
#[allow(dead_code)]
mod common;

use common::Live;
use common::slack::{APP_TOKEN, BOT_TOKEN, Slack};
use serde_json::{Value, json};

/// The parts of the tokens no file, output or error may hold.
const SECRETS: [&str; 4] = ["lanternappsecret", "lanternbotsecret", "7788", "5566"];

fn hides_tokens(what: &str, text: &str) {
    for secret in SECRETS {
        assert!(!text.contains(secret), "{what} holds {secret}: {text}");
    }
}

/// No file of the case's home but its fake Keychain holds a token.
fn no_token_on_disk(live: &Live) {
    let mut dirs = vec![live.home.clone()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !path.ends_with("keychain") {
                    dirs.push(path);
                }
                continue;
            }
            let bytes = std::fs::read(&path).unwrap_or_default();
            hides_tokens(
                &path.display().to_string(),
                &String::from_utf8_lossy(&bytes),
            );
        }
    }
}

#[test]
fn manifest_asks_for_three_scopes_and_one_event() {
    let live = Live::new();
    let (code, out, _) = live.run(&["slack", "manifest", "--name", "Tide: bot"], "", &[]);
    assert_eq!(code, Some(0));
    for line in [
        "  name: \"Tide: bot\"",
        "    display_name: \"Tide: bot\"",
        "      - app_mentions:read\n      - chat:write\n      - users:read\n",
        "    bot_events:\n      - app_mention\n",
        "  socket_mode_enabled: true",
    ] {
        assert!(out.contains(line), "{line}\n{out}");
    }
    let (code, link, _) = live.run(&["slack", "manifest", "--link"], "", &[]);
    assert_eq!(code, Some(0));
    let start = "https://api.slack.com/apps?new_app=1&manifest_yaml=display_information%3A%0A%20%20name%3A%20Mesa%0A";
    assert!(link.starts_with(start), "{link}");
    let long = "x".repeat(36);
    assert_eq!(
        live.run(&["slack", "manifest", "--name", &long], "", &[]).0,
        Some(2)
    );
}

#[test]
fn connect_proves_both_tokens_then_status_and_disconnect() {
    let live = Live::new();
    let slack = Slack::new(&live);
    let env = slack.env();
    let before = live.json(&["slack", "status", "--json"], &env);
    assert_eq!(
        before["data"],
        json!({"connected": false, "status": "disconnected"})
    );
    let connected = slack.connect(&live);
    assert_eq!(connected["team"]["name"], "Lantern Cove");
    assert!(!connected["receipt"].is_null(), "{connected}");
    hides_tokens("connect", &connected.to_string());
    let config = live.json(&["config", "--json"], &env);
    assert_eq!(
        config["data"]["slack"],
        json!({"teamId": "T0TIDE", "team": "Lantern Cove", "url": "https://lantern-cove.slack.com/",
            "appId": "A0TIDE", "botUserId": "U0BOT", "me": "U0OWNER", "askers": [], "asks": true})
    );
    for (item, token) in [("app-token", APP_TOKEN), ("bot-token", BOT_TOKEN)] {
        assert_eq!(
            live.read(&format!("keychain/mesa.default.slack.{item}")),
            token
        );
    }
    no_token_on_disk(&live);
    let status = live.json(&["slack", "status", "--json"], &env)["data"].clone();
    assert_eq!(status["status"], "connected");
    assert_eq!(status["token"], "ok");
    assert_eq!(status["bot"], json!({"id": "U0BOT", "name": "mesa"}));

    slack.answers(
        "auth.test",
        Some(json!({"ok": false, "error": "token_revoked"})),
    );
    let status = live.json(&["slack", "status", "--json"], &env)["data"].clone();
    assert_eq!(status["status"], "needs-reconnect");
    assert_eq!(status["error"], "token_revoked");
    let (_, text, _) = live.run(&["slack", "status"], "", &env);
    assert!(
        text.starts_with("needs reconnect: Lantern Cove (token_revoked)"),
        "{text}"
    );

    let gone = live.json(&["slack", "disconnect", "--json"], &env);
    assert_eq!(gone["data"]["removed"], true);
    assert_eq!(
        std::fs::read_dir(live.home.join("keychain"))
            .unwrap()
            .count(),
        0
    );
    let config = live.json(&["config", "--json"], &env);
    assert!(config["data"].get("slack").is_none(), "{config}");
    let again = live.json(&["slack", "disconnect", "--json"], &env);
    assert_eq!(again["data"]["removed"], false);
}

#[test]
fn people_lists_who_is_there_before_anything_is_connected() {
    let live = Live::new();
    let slack = Slack::new(&live);
    let env = slack.env();
    let people = || live.run(&["slack", "people", "--json"], BOT_TOKEN, &env);
    let (code, out, err) = people();
    assert_eq!(code, Some(0), "{err}");
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap()["data"],
        json!([{"id": "U0KELP", "name": "Kelp"}, {"id": "U0OWNER", "name": "Wren"}])
    );
    no_token_on_disk(&live);
    for (error, exit) in [("invalid_auth", 2), ("missing_scope", 1)] {
        slack.answers("users.list", Some(json!({"ok": false, "error": error})));
        let (code, out, err) = people();
        assert_eq!(code, Some(exit));
        hides_tokens("people", &format!("{out}{err}"));
    }
    let (code, _, _) = live.run(&["slack", "people"], APP_TOKEN, &env);
    assert_eq!(code, Some(2));
}

#[test]
fn a_token_that_does_not_prove_is_never_saved_nor_shown() {
    let live = Live::new();
    let slack = Slack::new(&live);
    let env = slack.env();
    let connect = |tokens: &str, me: &str| {
        let (code, out, err) = live.run(&["slack", "connect", "--me", me], tokens, &env);
        hides_tokens("connect", &format!("{out}{err}"));
        assert!(
            !live
                .home
                .join("keychain/mesa.default.slack.app-token")
                .exists()
        );
        assert!(
            !live
                .home
                .join("keychain/mesa.default.slack.bot-token")
                .exists()
        );
        (code, err)
    };
    let both = format!("{BOT_TOKEN} {APP_TOKEN}");
    // A wrong prefix is refused before Slack hears of it.
    let (code, err) = connect("xoxp-5566-lanternbotsecret xapp-1-7788", "U0OWNER");
    assert_eq!(code, Some(2));
    assert!(err.contains("starts with xoxb-"), "{err}");
    let (code, _) = connect(&both, "wren");
    assert_eq!(code, Some(2));
    assert!(slack.called("auth.test").is_empty());
    let (code, err) = connect(&both, "U0BOT");
    assert_eq!(code, Some(2));
    assert!(err.contains("not the bot's"), "{err}");
    for method in ["auth.test", "apps.connections.open"] {
        slack.answers(method, Some(json!({"ok": false, "error": "invalid_auth"})));
        let (code, err) = connect(&both, "U0OWNER");
        assert_eq!(code, Some(2));
        assert!(err.contains("invalid_auth; nothing was saved"), "{err}");
        slack.answers(method, None);
    }
    // An error that is no code is not passed on.
    slack.answers(
        "auth.test",
        Some(json!({"ok": false, "error": format!("bad {BOT_TOKEN}")})),
    );
    assert_eq!(connect(&both, "U0OWNER").0, Some(1));
    let config: Value = live.json(&["config", "--json"], &env);
    assert!(config["data"].get("slack").is_none());
    no_token_on_disk(&live);
}

#[test]
fn connect_says_to_turn_on_delayed_events() {
    let live = Live::new();
    let slack = Slack::new(&live);
    let args = ["slack", "connect", "--me", "U0OWNER"];
    let (code, said, err) = live.run(&args, &format!("{BOT_TOKEN} {APP_TOKEN}"), &slack.env());
    assert_eq!(code, Some(0), "{err}");
    assert!(
        said.contains("turn on Delayed Events: without it, a mention sent while this Mac is away"),
        "{said}"
    );
}

#[test]
fn a_session_cannot_change_who_slack_listens_to() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    live.session("a1b2c3d4", json!({}));
    let mut env = slack.env().to_vec();
    env.push(("MESA_SESSION_ID", "a1b2c3d4"));
    let (code, _, err) = live.run(&["config", "set", "slack.me", "U0PEBBLE"], "", &env);
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("outside a Mesa session"), "{err}");
}

#[test]
fn a_renamed_profile_keeps_slack_connected() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    let env = slack.env();
    live.json(&["slack", "serve", "--uninstall", "--json"], &env);
    let (code, out, err) = live.run(&["profile", "rename", "default", "tide"], "", &env);
    assert_eq!(code, Some(0), "{out}{err}");
    let status = live.json(&["--profile", "tide", "slack", "status", "--json"], &env);
    assert_eq!(status["data"]["token"], "ok");
    assert!(
        !live
            .home
            .join("keychain/mesa.default.slack.bot-token")
            .exists()
    );
}
