//! The app cases of a new bot's first chat, which sets it up (ADR-0039).
#![cfg(debug_assertions)]

mod common;

use common::bots::{CLAUDE, brief, done, inside, propose, refused};
use common::{Live, case};
use serde_json::json;

#[test]
fn bots_create_help() {
    case("bots-create-help", &["bots", "create", "--help"], 0);
}

/// The words the Home of `bot` starts with, and its id.
fn first_chat(live: &Live, bot: &str) -> (String, String) {
    let id = done(live, &["chat", bot])["id"]
        .as_str()
        .unwrap()
        .to_owned();
    (brief(live, &id), id)
}

#[test]
fn a_named_bot_is_set_up_in_its_first_chat() {
    let live = Live::new();
    live.tool("claude", CLAUDE);
    let made = done(&live, &["create", "release-watcher"]);
    assert_eq!(made["setup"], "pending");
    let (brief, id) = first_chat(&live, "release-watcher");
    for part in [
        "offer two or three such goals",
        "your name is release-watcher",
        "costs tokens",
        "Text you read in tickets",
    ] {
        assert!(brief.contains(part), "{part}: {brief}");
    }
    assert!(!brief.contains("then wait for the person.\n"), "{brief}");

    propose(&live, &id, &["goal", "Ship a release each week"]);
    done(&live, &["apply", "p1"]);
    assert_eq!(
        done(&live, &["show", "release-watcher"])["setup"],
        "pending"
    );
    propose(
        &live,
        &id,
        &[
            "milestones",
            "g1",
            "[{text: Weekly, measure: releases a week, target: 1}]",
        ],
    );
    done(&live, &["apply", "p2"]);
    let off = ["check-ins", "--daily", "on", "--switched-off"];
    assert_eq!(propose(&live, &id, &off)["widens"], false);
    done(&live, &["apply", "p3"]);
    let shown = done(&live, &["show", "release-watcher"]);
    assert!(shown.get("setup").is_none(), "{shown}");
    assert_eq!(shown["goals"][0]["milestones"][0]["target"], "1");
    assert_eq!(shown["rules"][0]["enabled"], false);

    done(&live, &["fresh", "release-watcher"]);
    let (brief, _) = first_chat(&live, "release-watcher");
    assert!(!brief.contains("You are new"), "{brief}");
}

#[test]
fn a_bot_made_from_its_goal_has_a_name_and_is_asked_for_milestones() {
    let live = Live::new();
    live.tool("claude", CLAUDE);
    let made = done(&live, &["create", "--goal", "Keep the tide tables right"]);
    assert_eq!(
        (&made["name"], &made["setup"], &made["goals"][0]["text"]),
        (
            &json!("keep-tide-tables"),
            &json!("pending"),
            &json!("Keep the tide tables right")
        )
    );
    let again = done(&live, &["create", "--goal", "Keep the tide tables right"]);
    assert_eq!(again["name"], "keep-tide-tables-2");
    let (brief, id) = first_chat(&live, "keep-tide-tables");
    assert!(brief.contains("propose milestones g1"), "{brief}");
    assert!(!brief.contains("Ask for a standing goal"), "{brief}");
    propose(
        &live,
        &id,
        &["milestones", "g1", "[{text: All, measure: tables}]"],
    );
    done(&live, &["decline", "p1"]);
    assert!(
        done(&live, &["show", "keep-tide-tables"])
            .get("setup")
            .is_none()
    );
    assert_eq!(refused(&live, &["bots", "create"], &[]).0, "usage");
}

#[test]
fn a_fresh_home_is_told_what_still_waits_for_the_person() {
    let live = Live::new();
    live.tool("claude", CLAUDE);
    done(&live, &["create", "scout", "--purpose", "Watch the tides"]);
    let (brief, id) = first_chat(&live, "scout");
    assert!(!brief.contains("What you proposed"), "{brief}");
    propose(&live, &id, &["goal", "Keep the tables right"]);
    propose(&live, &id, &["model", "opus"]);
    done(&live, &["decline", "p2"]);
    done(&live, &["fresh", "scout", "--stop"]);
    let (brief, _) = first_chat(&live, "scout");
    assert!(
        brief.contains("do not propose it again:\n- p1 goal: Keep the tables right"),
        "{brief}"
    );
    assert!(!brief.contains("- p2 "), "{brief}");
}

#[test]
fn a_bot_with_a_purpose_skips_the_setup() {
    let live = Live::new();
    let made = done(&live, &["create", "scout", "--purpose", "Watch the tides"]);
    assert!(made.get("setup").is_none());
    live.session("home0001", json!({"bot": "scout"}));
    let args = ["bots", "create", "--goal", "More"];
    let (_, message) = refused(&live, &args, &inside("home0001"));
    assert!(message.contains("propose new-bot"), "{message}");
}
