//! The app cases of a bot's rules (ADR-0039): asked in its Home by the automations tick.
#![cfg(debug_assertions)]

mod common;

use common::Live;
use common::bots::{chat, hook, inside, once, refused, scout, set, with_claude};
use serde_json::{Value, json};

const LEDGER: &str = ".mesa/default/automation-state.yaml";
const RULE: &str =
    "{name: tides, when: cron, cron: '* * * * *', run: ask, bot: Scout, prompt: 'Read the tides'}";

/// The scheduler marked installed, its last look long enough ago for every cron to be due.
fn scheduled(live: &Live) {
    let ledger = json!({"installed": true, "observations": {}, "observedAt": "2026-01-01T10:00:00.000Z", "runs": []});
    live.write(LEDGER, &ledger.to_string());
}

fn add(live: &Live, rule: &str) -> Value {
    live.json(&["automations", "add", rule, "--json"], &[])["data"].clone()
}

/// The runs one tick did.
fn tick(live: &Live) -> Value {
    live.json(&["automations", "tick", "--json"], &[])["data"]["runs"].clone()
}

/// Every cron due again.
fn later(live: &Live) {
    let ledger = live.read(LEDGER);
    let at = ledger
        .lines()
        .find(|l| l.starts_with("observedAt:"))
        .unwrap();
    live.write(
        LEDGER,
        &ledger.replace(at, "observedAt: 2026-01-01T10:00:00.000Z"),
    );
}

fn runs(live: &Live) -> Value {
    let (_, out, err) = live.run(&["automations", "status", "--json"], "", &[]);
    let said: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"));
    said["data"]["runs"].clone()
}

#[test]
fn a_bots_rule_is_checked_and_starts_trusted() {
    let live = Live::new();
    scout(&live);
    let rule = add(&live, RULE);
    assert_eq!(
        (&rule["bot"], &rule["project"], &rule["guardrail"]),
        (&json!("scout"), &json!("lantern-cove"), &json!("allow"))
    );
    for (wrong, code) in [
        ("name: a, run: ask, prompt: x, bot: nobody", "not_found"),
        ("name: b, run: ask, bot: scout", "invalid_config"),
        ("name: c, run: ask, prompt: x", "invalid_config"),
        (
            "name: d, project: lantern-cove, run: open, goal: x, bot: scout, guardrail: ask",
            "invalid_config",
        ),
    ] {
        let wrong = format!("{{{wrong}, when: cron, cron: '0 9 * * *'}}");
        let args = ["automations", "add", &wrong];
        assert_eq!(refused(&live, &args, &[]).0, code, "{wrong}");
    }
    let listed = live.json(&["automations", "list", "--json"], &[]);
    assert_eq!(listed["data"][0]["bot"], "scout");
    // A bot of no project has its rules in General.
    set(&live, &["project", ""]);
    let general = add(&live, &RULE.replace("tides", "general"));
    assert_eq!(general["project"], "__mesa_general__");
    let shown = live.json(&["bots", "show", "scout", "--json"], &[]);
    assert_eq!(shown["data"]["rules"], json!([rule, general]));
}

#[test]
fn a_due_run_asks_the_bot_in_its_home_and_waits_while_it_works() {
    let live = with_claude();
    scheduled(&live);
    add(&live, RULE);
    let done = tick(&live)[0].clone();
    assert_eq!(done["status"], "done", "{done}");
    assert_eq!(done["result"]["home"], "started");
    let id = done["result"]["session"].as_str().unwrap().to_owned();
    let typed = format!("typed-{id}");
    assert_eq!(once(&live, &typed, "tides"), "Read the tides\n");

    hook(&live, &id, "UserPromptSubmit");
    later(&live);
    let waits = tick(&live)[0].clone();
    assert_eq!(waits["status"], "queued", "{waits}");
    let reason = waits["reason"].as_str().unwrap();
    assert!(
        reason.contains("scout's Home") && reason.contains("working"),
        "{reason}"
    );
    // Due again while it waits, it is asked once.
    later(&live);
    tick(&live);
    assert_eq!(runs(&live).as_array().unwrap().len(), 2);

    hook(&live, &id, "Stop");
    let done = tick(&live)[0].clone();
    assert_eq!(
        (
            &done["status"],
            &done["result"]["session"],
            &done["result"]["home"]
        ),
        (&json!("done"), &json!(id), &json!("open")),
        "{done}"
    );
    let typed = once(&live, &typed, "tides\nRead");
    assert_eq!(typed, "Read the tides\nRead the tides\n");
}

#[test]
fn a_ticket_rule_tells_the_bot_which_ticket() {
    let live = with_claude();
    let rule = add(
        &live,
        "{name: triage, when: ticket, run: ask, bot: scout, prompt: 'Look for duplicates'}",
    );
    let run = json!({"id": "01M9VTEE2KK5FQ6Z7X8X8TJR03", "rule": rule, "status": "queued",
        "trigger": {"kind": "ticket", "at": "2026-01-02T09:00:00.000Z", "value": "jira:LC-1", "view": "Sprint"}});
    let ledger = json!({"installed": true, "observations": {}, "runs": [run]});
    live.write(LEDGER, &ledger.to_string());
    let done = tick(&live)[0].clone();
    let id = done["result"]["session"]
        .as_str()
        .unwrap_or_else(|| panic!("{done}"));
    assert_eq!(
        once(&live, &format!("typed-{id}"), "Sprint"),
        "Look for duplicates\n\n[mesa] New ticket jira:LC-1 in view Sprint.\n"
    );
}

#[test]
fn a_rule_that_asks_waits_in_the_inbox() {
    let live = with_claude();
    scheduled(&live);
    add(&live, &RULE.replace('}', ", guardrail: ask}"));
    assert_eq!(tick(&live), json!([]));
    let run = runs(&live)[0].clone();
    assert_eq!(run["status"], "pending");
    let notices = || live.json(&["notifications", "--json"], &[])["data"].to_string();
    assert!(
        notices().contains("scout asks before it runs tides"),
        "{}",
        notices()
    );
    let id = run["id"].as_str().unwrap();
    live.json(&["automations", "approve", id, "--json"], &[]);
    assert!(!notices().contains("asks before"));
    assert_eq!(tick(&live)[0]["status"], "done");
}

#[test]
fn a_bots_rules_follow_its_name_and_stop_with_it() {
    let live = with_claude();
    scheduled(&live);
    add(&live, RULE);
    add(&live, &RULE.replace("tides", "charts"));
    let (id, _) = chat(&live);
    hook(&live, &id, "UserPromptSubmit");
    tick(&live);
    set(&live, &["name", "lookout"]);
    hook(&live, &id, "Stop");
    let done = tick(&live);
    // The Home takes one at a time.
    assert_eq!(
        (&done[0]["status"], &done[1]["status"]),
        (&json!("done"), &json!("queued")),
        "{done}"
    );
    let removed = live.json(&["bots", "remove", "lookout", "--stop", "--json"], &[]);
    assert_eq!(removed["data"]["rulesDisabled"], 2);
    let listed = live.json(&["automations", "list", "--json"], &[])["data"].clone();
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["enabled"] == false && r["bot"] == "lookout"),
        "{listed}"
    );
}

#[test]
fn a_bot_changes_no_rule() {
    let live = Live::new();
    scout(&live);
    add(&live, RULE);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    for args in [
        &["automations", "add", &RULE.replace("tides", "more")][..],
        &["automations", "disable", "tides"],
        &["automations", "remove", "tides"],
        &["automations", "approve", "x"],
    ] {
        let (code, message) = refused(&live, args, &inside("work0001"));
        assert_eq!(code, "usage", "{args:?}");
        assert!(message.contains("is the person's"), "{message}");
    }
}
