//! The app cases of a bot's Heartbeat, check-ins and reports (ADR-0039).
#![cfg(debug_assertions)]

mod common;

use common::bots::{
    chat, goal, hook, inside, later, once, refused, runs, scheduled, scout, set, tick, with_claude,
};
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn bots_checkins_help() {
    case("bots-checkins-help", &["bots", "checkins", "--help"], 0);
}

fn proactive(live: &Live) -> Value {
    live.json(&["bots", "show", "scout", "--json"], &[])["data"]["proactive"].clone()
}

#[test]
fn presets_are_rules_of_a_bot_with_a_goal() {
    let live = Live::new();
    scout(&live);
    let on = ["bots", "heartbeat", "scout", "on"];
    let (code, message) = refused(&live, &on, &[]);
    assert!(
        code == "usage" && message.contains("no active goal"),
        "{message}"
    );
    let (_, message) = refused(&live, &["bots", "checkins", "scout", "--daily", "on"], &[]);
    assert!(message.contains("no active goal"), "{message}");
    // Nothing to turn off is no error.
    live.json(&["bots", "heartbeat", "scout", "off", "--json"], &[]);
    goal(&live);

    let (_, said, _) = live.run(&on, "", &[]);
    assert!(said.contains("is unknown until it has run once"), "{said}");
    assert!(said.contains("mesa automations install"), "{said}");
    scheduled(&live);
    let hourly = proactive(&live)["heartbeat"].clone();
    assert_eq!(
        (&hourly["on"], &hourly["every"]),
        (&json!(true), &json!("1h"))
    );
    let next = hourly["next"].as_str().unwrap();
    assert!(next.ends_with(":00:00.000Z"), "{next}");
    let every = [&on[..], &["--every", "4h", "--json"]].concat();
    live.json(&every, &[]);
    // On again with no interval keeps the one it has.
    live.json(&[&on[..], &["--json"]].concat(), &[]);
    let rules = live.json(&["automations", "list", "--json"], &[])["data"].clone();
    assert_eq!(
        rules,
        json!([{"name": "scout heartbeat", "project": "lantern-cove", "enabled": true, "when": "cron",
            "cron": "0 */4 * * *", "run": "ask", "bot": "scout", "preset": "heartbeat", "guardrail": "allow"}])
    );

    let all = [
        "bots",
        "checkins",
        "scout",
        "--daily",
        "on",
        "--weekly",
        "Friday",
        "--monthly",
        "on",
        "--json",
    ];
    let block = live.json(&all, &[])["data"]["proactive"].clone();
    assert_eq!(block["weekly"]["weekday"], "friday", "{block}");
    assert!(block["monthly"]["next"].is_string() && block["daily"]["last"].is_null());
    live.json(
        &["bots", "checkins", "scout", "--weekly", "off", "--json"],
        &[],
    );
    let block = proactive(&live);
    assert_eq!(
        (&block["weekly"]["on"], &block["daily"]["on"]),
        (&json!(false), &json!(true))
    );

    for wrong in [
        &["bots", "heartbeat", "scout", "maybe"][..],
        &["bots", "heartbeat", "scout", "on", "--every", "5m"],
        &["bots", "checkins", "scout"],
        &["bots", "checkins", "scout", "--weekly", "someday"],
        &[
            "automations",
            "add",
            "{name: x, run: ask, bot: scout, preset: daily, when: cron, cron: '0 9 * * *'}",
        ],
    ] {
        assert_eq!(refused(&live, wrong, &[]).0, "usage", "{wrong:?}");
    }
    live.session("home0001", json!({"bot": "scout"}));
    let (_, message) = refused(&live, &on, &inside("home0001"));
    assert!(message.contains("is the person's"), "{message}");

    set(&live, &["name", "lookout"]);
    let names = live.json(&["automations", "list", "--json"], &[])["data"].clone();
    assert_eq!(
        (&names[0]["name"], &names[0]["bot"]),
        (&json!("lookout heartbeat"), &json!("lookout"))
    );
}

#[test]
fn a_heartbeat_asks_the_home_and_is_skipped_while_it_works_or_is_paused() {
    let live = with_claude();
    goal(&live);
    scheduled(&live);
    live.json(
        &[
            "bots",
            "heartbeat",
            "scout",
            "on",
            "--every",
            "30m",
            "--json",
        ],
        &[],
    );
    let done = tick(&live)[0].clone();
    assert_eq!(done["status"], "done", "{done}");
    let id = done["result"]["session"].as_str().unwrap().to_owned();
    let typed = once(&live, &format!("typed-{id}"), "one short line");
    assert!(typed.starts_with("[mesa] Heartbeat."), "{typed}");
    assert!(
        typed.contains(
            "- g1 Keep the tables right\n  - m1 None wrong: wrong heights, target 0, was 4 on 2026-01-02"
        ),
        "{typed}"
    );

    hook(&live, &id, "UserPromptSubmit");
    later(&live);
    let skipped = tick(&live)[0].clone();
    assert_eq!(
        (&skipped["status"], &skipped["reason"]),
        (&json!("skipped"), &json!("busy"))
    );
    assert!(skipped["endedAt"].is_string());
    let last = proactive(&live)["heartbeat"]["last"].clone();
    assert_eq!(
        (&last["status"], &last["reason"]),
        (&json!("skipped"), &json!("busy"))
    );

    hook(&live, &id, "PermissionRequest");
    later(&live);
    assert_eq!(tick(&live)[0]["reason"], "busy");

    hook(&live, &id, "Stop");
    live.json(&["bots", "pause", "scout", "--json"], &[]);
    later(&live);
    assert_eq!(tick(&live)[0]["reason"], "paused");
    // Nothing piled up for the resume.
    let resumed = live.json(&["bots", "resume", "scout", "--json"], &[]);
    assert_eq!(resumed["data"]["items"][0]["result"]["runs"], 0);
    assert_eq!(runs(&live).as_array().unwrap().len(), 4);

    let bots = live.read(".mesa/default/bots.yaml");
    live.write(
        ".mesa/default/bots.yaml",
        &bots.replacen("state: active", "state: done", 1),
    );
    later(&live);
    assert_eq!(tick(&live)[0]["reason"], "no active goal");
}

#[test]
fn a_check_in_waits_for_a_busy_home_and_is_skipped_by_a_pause() {
    let live = with_claude();
    goal(&live);
    scheduled(&live);
    let (id, _) = chat(&live);
    hook(&live, &id, "UserPromptSubmit");
    live.json(
        &["bots", "checkins", "scout", "--daily", "on", "--json"],
        &[],
    );
    assert_eq!(tick(&live)[0]["status"], "queued");
    live.json(&["bots", "pause", "scout", "--json"], &[]);
    let skipped = tick(&live)[0].clone();
    assert_eq!(
        (&skipped["status"], &skipped["reason"]),
        (&json!("skipped"), &json!("paused"))
    );
}

#[test]
fn reports_are_notes_in_the_bots_folder_and_follow_its_name() {
    let live = Live::new();
    scout(&live);
    let list = |name: &str| live.json(&["bots", "reports", name, "--json"], &[])["data"].clone();
    assert_eq!(list("scout"), json!([]));
    live.session("home0001", json!({"bot": "scout"}));
    live.session("mine0001", json!({}));
    let save = |day: &str, session: &str| {
        let path = format!("bots/scout/reports/{day}-weekly.md");
        let args = [
            "vault",
            "save",
            "note",
            "--title",
            "scout weekly",
            "--path",
            &path,
            "--json",
        ];
        live.run(&args, "The tables are right.", &inside(session))
    };
    for day in ["2026-01-02", "2026-01-09"] {
        let (status, out, err) = save(day, "home0001");
        assert_eq!(status, Some(0), "{out}{err}");
    }
    let (status, out, _) = save("2026-01-16", "mine0001");
    assert!(
        status != Some(0) && out.contains("only scout's own sessions"),
        "{out}"
    );
    let reports = list("scout");
    assert_eq!(reports.as_array().unwrap().len(), 2);
    assert_eq!(
        (&reports[0]["path"], &reports[0]["title"]),
        (
            &json!("bots/scout/reports/2026-01-09-weekly.md"),
            &json!("scout weekly")
        )
    );
    set(&live, &["name", "lookout"]);
    assert_eq!(
        list("lookout")[1]["path"],
        "bots/lookout/reports/2026-01-02-weekly.md"
    );
}
