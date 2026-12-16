//! The app cases of a bot's goals, milestones and readings (ADR-0039).
#![cfg(debug_assertions)]

mod common;

use common::bots::{argv, chat, inside, refused, scout, with_claude};
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn bots_milestones_add_help() {
    case(
        "bots-milestones-add-help",
        &["bots", "milestones", "add", "--help"],
        0,
    );
}

fn done(live: &Live, args: &[&str]) -> Value {
    live.json(&[&["bots"], args, &["--json"]].concat(), &[])["data"].clone()
}

fn with_goal(live: &Live) {
    done(live, &["goals", "add", "scout", "Keep the tests steady"]);
    let milestone = ["milestones", "add", "scout", "g1", "No flaky tests"];
    let measure = ["--measure", "flaky tests per week", "--target", "0"];
    done(live, &[&milestone[..], &measure].concat());
}

#[test]
fn a_bot_has_goals_with_milestones_and_readings() {
    let live = Live::new();
    scout(&live);
    let (_, said, _) = live.run(&["bots", "goals", "scout"], "", &[]);
    assert_eq!(said, "scout has no goal yet\n");
    assert_eq!(done(&live, &["show", "scout"])["goals"], json!([]));
    with_goal(&live);
    for value in ["7", "4"] {
        done(
            &live,
            &["reading", "scout", "m1", value, "--note", "counted"],
        );
    }
    let goals = done(&live, &["goals", "scout"]);
    let milestone = &goals[0]["milestones"][0];
    assert_eq!(
        (&goals[0]["id"], &goals[0]["state"], &milestone["target"]),
        (&json!("g1"), &json!("active"), &json!("0"))
    );
    let values: Vec<&Value> = milestone["readings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| &r["value"])
        .collect();
    assert_eq!(values, ["7", "4"]);
    assert_eq!(done(&live, &["show", "scout"])["goals"], goals);
    let (_, said, _) = live.run(&["bots", "goals", "scout"], "", &[]);
    assert!(
        said.starts_with(
            "g1 Keep the tests steady\n  m1 No flaky tests: flaky tests per week, target 0, 4 on "
        ),
        "{said}"
    );

    done(
        &live,
        &["milestones", "edit", "scout", "m1", "--target", ""],
    );
    done(
        &live,
        &["goals", "edit", "scout", "g1", "Keep them all steady"],
    );
    let goals = done(&live, &["goals", "scout"]);
    assert_eq!(goals[0]["text"], "Keep them all steady");
    assert!(goals[0]["milestones"][0].get("target").is_none());
    done(&live, &["milestones", "remove", "scout", "m1"]);
    done(&live, &["goals", "remove", "scout", "g1"]);
    assert_eq!(done(&live, &["goals", "scout"]), json!([]));
}

#[test]
fn a_state_changes_only_from_the_ones_it_follows() {
    let live = Live::new();
    scout(&live);
    with_goal(&live);
    for (what, id) in [("goals", "g1"), ("milestones", "m1")] {
        for (verb, state) in [
            ("pause", "paused"),
            ("resume", "active"),
            ("done", "done"),
            ("reopen", "active"),
        ] {
            let data = done(&live, &[what, verb, "scout", id]);
            assert_eq!(
                data[what.trim_end_matches('s')]["state"],
                state,
                "{what} {verb}"
            );
        }
        let args = ["bots", what, "reopen", "scout", id];
        assert_eq!(refused(&live, &args, &[]).0, "usage");
    }
    for (args, code) in [
        (&["bots", "goals", "pause", "scout", "g9"][..], "not_found"),
        (&["bots", "goals", "add", "scout", " "], "usage"),
        (&["bots", "milestones", "edit", "scout", "m1"], "usage"),
        (&["bots", "reading", "scout", "m9", "1"], "not_found"),
    ] {
        assert_eq!(refused(&live, args, &[]).0, code, "{args:?}");
    }
}

#[test]
fn a_bot_records_readings_and_only_the_person_changes_its_goals() {
    let live = Live::new();
    scout(&live);
    with_goal(&live);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("mine0001", json!({}));
    let reading = ["bots", "reading", "scout", "m1", "3"];
    live.json(&[&reading[..], &["--json"]].concat(), &inside("home0001"));
    assert_eq!(refused(&live, &reading, &inside("mine0001")).0, "usage");
    for args in [
        &["bots", "goals", "add", "scout", "Rest"][..],
        &["bots", "goals", "done", "scout", "g1"],
        &["bots", "milestones", "pause", "scout", "m1"],
    ] {
        let (_, message) = refused(&live, args, &inside("home0001"));
        assert!(message.contains("is the person's"), "{message}");
    }
}

#[test]
fn the_brief_has_the_active_goals_and_no_wake_without_one() {
    let live = with_claude();
    with_goal(&live);
    done(&live, &["goals", "add", "scout", "Draw the charts"]);
    done(&live, &["goals", "pause", "scout", "g2"]);
    done(&live, &["reading", "scout", "m1", "4"]);
    let (id, _) = chat(&live);
    let brief = argv(&live, &id);
    assert!(
        brief.contains("- g1 Keep the tests steady\n  - m1 No flaky tests: flaky tests per week, target 0, was 4 on"),
        "{brief}"
    );
    assert!(brief.contains("mesa bots reading scout"), "{brief}");
    assert!(!brief.contains("Draw the charts"), "{brief}");

    done(&live, &["heartbeat", "scout", "on"]);
    live.json(
        &["automations", "disable", "scout heartbeat", "--json"],
        &[],
    );
    done(&live, &["goals", "done", "scout", "g1"]);
    for args in [
        &["bots", "heartbeat", "scout", "on"][..],
        &["automations", "enable", "scout heartbeat"],
    ] {
        let (_, message) = refused(&live, args, &[]);
        assert!(message.contains("no active goal"), "{message}");
    }
}
