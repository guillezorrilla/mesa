//! The app cases of what a bot proposes and the person answers (ADR-0039).

use crate::common;

use common::bots::{done, inside, propose, refused, scout, set, tick};
use common::{Live, case};
use serde_json::{Value, json};

const FILE: &str = ".mesa/default/bot-proposals.yaml";

#[test]
fn bots_propose_help() {
    case("bots-propose-help", &["bots", "propose", "--help"], 0);
}

/// `scout` with a Home and a worker of it, and a session of the person's.
fn crew() -> Live {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    live.session("mine0001", json!({}));
    live
}

fn id(proposal: &Value) -> &str {
    proposal["id"].as_str().unwrap()
}

/// The news that waits for the Home.
fn news(live: &Live) -> Vec<String> {
    let reports = live.json(&["reports", "home0001", "--json"], &[]);
    let reports = reports["data"]["reports"].as_array().unwrap().clone();
    let said = |r: &Value| r["message"].as_str().unwrap().to_owned();
    reports.iter().map(said).collect()
}

#[test]
fn a_bot_proposes_and_the_person_applies() {
    let live = crew();
    for (args, hint) in [
        (
            &["bots", "set", "scout", "model", "opus"][..],
            "bots propose model|",
        ),
        (&["bots", "goals", "add", "scout", "Rest"], "propose goal "),
        (&["bots", "create", "other"], "propose new-bot "),
        (
            &["automations", "remove", "tides"],
            "propose rule --remove ",
        ),
        (&["bots", "pause", "scout"], "is the person's"),
        (&["bots", "remove", "scout"], "is the person's"),
    ] {
        for session in ["home0001", "work0001"] {
            let (code, message) = refused(&live, args, &inside(session));
            assert_eq!(code, "usage");
            assert!(message.contains(hint), "{message}");
        }
    }
    let proposal = propose(&live, "home0001", &["model", "opus"]);
    assert_eq!(
        (&proposal["from"], &proposal["to"], &proposal["widens"]),
        (
            &json!({"model": null}),
            &json!({"model": "opus"}),
            &json!(false)
        )
    );
    assert_eq!(done(&live, &["proposals", "scout"])[0], proposal);
    assert!(done(&live, &["show", "scout"]).get("model").is_none());
    let again = ["bots", "propose", "model", "opus", "--reason", "Again"];
    let (_, message) = refused(&live, &again, &inside("work0001"));
    assert!(message.contains("p1 proposes that already"), "{message}");
    assert_eq!(refused(&live, &again, &inside("mine0001")).0, "usage");
    let inbox = live.json(&["notifications", "--json"], &[]).to_string();
    assert!(
        inbox.contains("scout proposes model: default to opus"),
        "{inbox}"
    );

    for verb in ["apply", "decline", "undo", "ask-again"] {
        for session in ["home0001", "mine0001"] {
            let (_, message) = refused(&live, &["bots", verb, "p1"], &inside(session));
            assert!(message.contains("only a person"), "{message}");
        }
    }
    let applied = done(&live, &["apply", "p1"]);
    assert_eq!(applied["state"], "applied");
    assert!(applied["receipt"]["id"].is_string(), "{applied}");
    let receipt = live.json(&["receipts", "--json"], &[]).to_string();
    assert!(
        receipt.contains("The person applied scout's proposal p1: model: default to opus"),
        "{receipt}"
    );
    assert_eq!(done(&live, &["show", "scout"])["model"], "opus");
    assert_eq!(done(&live, &["proposals"]), json!([]));
    assert_eq!(done(&live, &["proposals", "--all"])[0]["state"], "applied");
    assert_eq!(
        news(&live),
        ["Your proposal p1 (model: default to opus) was applied by the person."]
    );
    let inbox = live.json(&["notifications", "--json"], &[]).to_string();
    assert!(!inbox.contains("scout proposes"), "{inbox}");
}

#[test]
fn a_slack_thread_reads_what_came_of_its_own_until_it_ends() {
    let live = crew();
    let slack = json!({"channel": "C0COVE", "thread": "1.1"});
    live.session("slak0001", json!({"bot": "scout", "slack": slack}));
    for set in [["model", "opus"], ["rename", "pilot"]] {
        propose(&live, "slak0001", &set);
    }
    let ids: Vec<Value> = done(&live, &["proposals", "scout"])
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].clone())
        .collect();
    let read = |id: &str| {
        let reports = live.json(&["reports", id, "--json"], &[]);
        reports["data"]["reports"].as_array().unwrap().len()
    };
    done(&live, &["decline", ids[0].as_str().unwrap()]);
    assert_eq!((read("slak0001"), read("home0001")), (1, 0));
    live.session(
        "slak0001",
        json!({"bot": "scout", "slack": slack, "endedAt": "2026-01-01T11:00:00.000Z"}),
    );
    done(&live, &["decline", ids[1].as_str().unwrap()]);
    assert_eq!(read("home0001"), 1);
}

#[test]
fn a_stale_one_is_refused_and_a_declined_one_says_why() {
    let live = crew();
    propose(&live, "home0001", &["model", "opus"]);
    set(&live, &["model", "sonnet"]);
    assert_eq!(done(&live, &["proposals"])[0]["stale"], true);
    let (_, message) = refused(&live, &["bots", "apply", "p1"], &[]);
    assert!(message.contains("is stale"), "{message}");
    done(&live, &["decline", "p1", "--reason", "I chose sonnet"]);
    assert_eq!(
        news(&live),
        ["Your proposal p1 (model: default to opus) was declined by the person: I chose sonnet."]
    );
    assert_eq!(done(&live, &["show", "scout"])["model"], "sonnet");
    let (_, message) = refused(&live, &["bots", "apply", "p1"], &[]);
    assert!(message.contains("is declined, not open"), "{message}");
}

#[test]
fn one_that_widens_needs_the_person_to_agree() {
    let live = crew();
    set(&live, &["permissionMode", "ask"]);
    let rule = r#"{name: tides, when: cron, cron: "0 8 * * *", prompt: Read the tides}"#;
    for (args, ids) in [
        (&["permission-mode", "trust"][..], "p1"),
        (&["rule", rule], "p2"),
        (&["new-bot", "gull", "--goal", "Count the gulls"], "p3"),
    ] {
        assert_eq!(propose(&live, "home0001", args)["widens"], true, "{args:?}");
        let (_, message) = refused(&live, &["bots", "apply", ids], &[]);
        assert!(message.contains("--widen"), "{message}");
        done(&live, &["apply", ids, "--widen"]);
    }
    let shown = done(&live, &["show", "scout"]);
    assert_eq!(shown["permissionMode"], "trust");
    assert_eq!(shown["rules"][0]["bot"], "scout");
    assert_eq!(
        done(&live, &["show", "gull"])["goals"][0]["text"],
        "Count the gulls"
    );
    let other = r#"{name: more, when: cron, cron: "0 8 * * *", prompt: Go, bot: gull}"#;
    let args = ["bots", "propose", "rule", other, "--reason", "So"];
    assert_eq!(refused(&live, &args, &inside("home0001")).0, "usage");
}

#[test]
fn an_undo_puts_back_what_each_kind_changed() {
    let live = crew();
    done(&live, &["goals", "add", "scout", "Keep the tables right"]);
    let state = || {
        let rules = live.json(&["automations", "list", "--json"], &[])["data"].clone();
        (
            done(&live, &["show", "scout"])["goals"].clone(),
            rules,
            done(&live, &["list"]),
        )
    };
    let before = state();
    let milestones = "[{text: None wrong, measure: wrong heights, target: 0}]";
    let rule = r#"{name: tides, when: cron, cron: "0 8 * * *", prompt: Read the tides}"#;
    for args in [
        &["goal", "Draw the charts"][..],
        &["goal", "--id", "g1", "--state", "paused"],
        &["milestones", "g1", milestones],
        &["check-ins", "--daily", "on", "--weekly", "monday"],
        &["heartbeat", "on", "--every", "2h", "--switched-off"],
        &["model", "opus", "--effort", "high"],
        &["permission-mode", "ask"],
        &["skills", "mesa"],
        &["rename", "harbour"],
        &["rule", rule],
        &["new-bot", "gull"],
    ] {
        let proposal = propose(&live, "home0001", args);
        if args[0] == "milestones" {
            let said = "milestone for \"Keep the tables right\": None wrong";
            assert_eq!(proposal["summary"], said);
        }
        let name = id(&proposal);
        done(&live, &["apply", name, "--widen"]);
        let held = done(&live, &["list"]);
        if args[0] != "rename" {
            assert_ne!(state(), before, "{args:?}");
        } else {
            assert!(held.to_string().contains("harbour"));
        }
        done(&live, &["undo", name]);
        assert_eq!(state(), before, "{args:?}");
        let (_, message) = refused(&live, &["bots", "undo", name], &[]);
        assert!(message.contains("is undone"), "{message}");
    }
    propose(&live, "home0001", &["model", "opus"]);
    done(&live, &["apply", "p12"]);
    set(&live, &["model", "sonnet"]);
    let (_, message) = refused(&live, &["bots", "undo", "p12"], &[]);
    assert!(message.contains("nothing of it to undo"), "{message}");
}

#[test]
fn a_new_bot_with_more_than_was_proposed_is_not_undone() {
    let live = crew();
    propose(&live, "home0001", &["new-bot", "gull"]);
    done(&live, &["apply", "p1", "--widen"]);
    done(&live, &["goals", "add", "gull", "Count the gulls"]);
    let (_, message) = refused(&live, &["bots", "undo", "p1"], &[]);
    assert!(message.contains("goals or rules of its own"), "{message}");
    done(&live, &["goals", "remove", "gull", "g1"]);
    done(&live, &["undo", "p1"]);
    assert_eq!(
        refused(&live, &["bots", "show", "gull"], &[]).0,
        "not_found"
    );
}

#[test]
fn an_unanswered_one_expires_and_can_be_asked_again() {
    let live = crew();
    let proposal = propose(&live, "home0001", &["model", "opus"]);
    let late = live.read(FILE).replace(
        proposal["expiresAt"].as_str().unwrap(),
        "2026-01-01T00:00:00.000Z",
    );
    live.write(FILE, &late);
    tick(&live);
    assert!(live.read(FILE).contains("state: expired"));
    assert_eq!(
        news(&live),
        ["Your proposal p1 (model: default to opus) expired with no answer."]
    );
    assert_eq!(refused(&live, &["bots", "apply", "p1"], &[]).0, "usage");
    let open = done(&live, &["ask-again", "p1"]);
    assert_eq!(
        (&open["state"], &open["stale"]),
        (&json!("open"), &json!(false))
    );
    done(&live, &["apply", "p1"]);
    assert_eq!(done(&live, &["show", "scout"])["model"], "opus");
}
