//! The app cases of what a bot costs (ADR-0039), over a usage ledger of its sessions.

use crate::common;

use common::bots::{
    SONNET, goal, hook, later, refused, row, scheduled, scout, set, tick, used, with_claude,
};
use common::{Live, case, now};
use serde_json::{Value, json};

const OLD: &str = "2026-01-02T09:00:00.000Z";

#[test]
fn bots_usage_help() {
    case("bots-usage-help", &["bots", "usage", "--help"], 0);
}

const OPUS: &str = "claude-opus-5-5";

#[test]
fn a_bots_homes_and_workers_are_summed_with_the_same_by_model() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout", "endedAt": OLD}));
    live.session("work0001", json!({"parent": "home0001", "endedAt": OLD}));
    live.session(
        "home0002",
        json!({"bot": "scout", "handoffFrom": "home0001"}),
    );
    live.session("work0002", json!({"parent": "home0002"}));
    live.session("mine0001", json!({}));
    let now = now();
    let recent = ["home0001", "home0002", "work0001", "mine0001"].map(|id| row(id, &now, SONNET));
    let mut rows = recent.to_vec();
    rows.extend([row("work0002", &now, OPUS), row("home0001", OLD, OPUS)]);
    used(&live, &rows);
    let args = ["bots", "usage", "scout", "--json"];
    let data = live.json(&args, &[])["data"].clone();
    assert_eq!(
        (
            &data["days"],
            &data["input"],
            &data["cacheRead"],
            &data["lastUsed"]
        ),
        (&json!(7), &json!(4_000_000), &json!(40), &json!(now)),
        "{data}"
    );
    // Three of sonnet at $2 a million, one of opus at $4.
    let usd = |v: &Value| v["estimatedCostUsd"].as_f64().unwrap().round();
    assert_eq!(usd(&data), 10.0);
    let models = data["models"].as_array().unwrap();
    assert_eq!(models.len(), 2, "{data}");
    let sonnet = models.iter().find(|m| m["model"] == SONNET).unwrap();
    assert_eq!(usd(&sonnet["totals"]), 6.0);
    let listed = live.json(&["bots", "list", "--json"], &[])["data"][0].clone();
    assert_eq!(listed["cost7dUsd"].as_f64().unwrap().round(), 10.0);
    let (_, said, _) = live.run(&["bots", "usage", "scout", "--days", "1"], "", &[]);
    assert!(said.starts_with("scout, last 1 days: $10.00"), "{said}");
    assert_eq!(
        refused(&live, &["bots", "usage", "scout", "--days", "3"], &[]).0,
        "usage"
    );
}

/// The ledger of an earlier version is taken in by the first look at the usage, and says the same after.
#[test]
fn a_ledger_of_an_earlier_version_costs_the_same_once_it_is_taken_in() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    let now = now();
    used(
        &live,
        &[row("home0001", OLD, OPUS), row("home0001", &now, SONNET)],
    );
    let cost = || live.json(&["bots", "list", "--json"], &[])["data"][0]["cost7dUsd"].clone();
    let usage = || live.json(&["usage", "--json"], &[])["data"].clone();
    let before = cost();
    assert_eq!(before.as_f64().unwrap().round(), 2.0);
    let first = usage();
    assert!(!live.home.join(".mesa/default/usage.json").exists());
    let old = live.read(".mesa/default/usage/2026-01.json");
    assert!(old.contains(OLD) && !old.contains(&now));
    assert_eq!((usage(), cost()), (first, before));
}

/// The app asks for the bots at every session event: the answer must not wait for a lock, nor write.
#[test]
fn a_list_of_the_bots_takes_no_lock_and_changes_no_file() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001", "endedAt": OLD}));
    used(&live, &[row("home0001", &now(), SONNET)]);
    // Its worker ended, which the next command that writes settles.
    let task = json!({"id": "t-parse000", "spec": "Parse the tides", "graph": "tides", "deps": [],
        "state": "running", "coordinator": "home0001", "worker": "work0001",
        "startedAt": OLD, "createdAt": OLD});
    live.write(
        ".mesa/default/tasks.json",
        &json!({"tasks": [task], "gates": []}).to_string(),
    );
    let files = ["usage.json", "tasks.json"].map(|name| format!(".mesa/default/{name}"));
    let before = files.clone().map(|file| live.read(&file));
    let list = || live.json(&["bots", "list", "--json"], &[])["data"][0].clone();
    let free = list();
    assert_eq!(free["cost7dUsd"].as_f64().unwrap().round(), 2.0, "{free}");
    assert_eq!(files.clone().map(|file| live.read(&file)), before);
    let held = json!({"pid": std::process::id(), "startedAt": now(), "token": "live"});
    for file in &files {
        live.write(&format!("{file}.lock"), &held.to_string());
    }
    let started = std::time::Instant::now();
    assert_eq!(list(), free);
    // A lock is waited for 2 s each.
    let took = started.elapsed().as_millis();
    assert!(took < 1900, "{took} ms");
    // Nor does a read that has something to save.
    let read = live.json(&["tasks", "--json"], &[]);
    assert_eq!(read["data"]["tasks"][0]["state"], "failed", "{read}");
    assert_eq!(files.clone().map(|file| live.read(&file)), before);
}

#[test]
fn a_rules_weekly_cost_goes_by_its_last_wake() {
    let live = with_claude();
    goal(&live);
    scheduled(&live);
    let daily = ["bots", "checkins", "scout", "--daily", "on"];
    live.json(&[&daily[..], &["--json"]].concat(), &[]);
    let shown = || live.json(&["bots", "show", "scout", "--json"], &[])["data"].clone();
    assert!(shown()["proactive"]["daily"]["weeklyCost"].is_null());
    let id = tick(&live)[0]["result"]["session"]
        .as_str()
        .unwrap()
        .to_owned();
    hook(&live, &id, "UserPromptSubmit");
    // The second of the run's start may be past the one `date` gives.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    used(&live, &[row(&id, &now(), SONNET)]);
    let shown = shown();
    let cost = &shown["proactive"]["daily"]["weeklyCost"];
    assert_eq!(
        (&cost["wakes"], &cost["tokens"]),
        (&json!(7), &json!(7_000_070))
    );
    assert_eq!(cost["estimatedCostUsd"].as_f64().unwrap().round(), 14.0);
    assert_eq!(shown["rules"][0]["weeklyCost"], *cost);
    // One that never ran goes by the bot's last wake.
    let (_, said, _) = live.run(
        &["bots", "checkins", "scout", "--weekly", "monday"],
        "",
        &[],
    );
    assert!(
        said.contains("about $2.00 a week: 1000010 tokens over 1 wakes"),
        "{said}"
    );
    let used = live.json(&["bots", "usage", "scout", "--json"], &[])["data"].clone();
    assert_eq!(used["turns"], 1);
}

#[test]
fn past_its_budget_a_bots_monitor_stops_and_runs_when_asked() {
    let live = with_claude();
    scheduled(&live);
    let rule = "{name: watch, bot: scout, when: cron, cron: '* * * * *', run: ask, prompt: Compare logs, monitor: {source: Jenkins, response: report}}";
    live.json(&["automations", "add", rule, "--json"], &[]);
    live.session("home0001", json!({"bot": "scout", "endedAt": OLD}));
    used(&live, &[row("home0001", &now(), SONNET)]);
    set(&live, &["budgetUsdPerWeek", "1.5"]);
    for _ in 0..2 {
        let skipped = tick(&live)[0].clone();
        later(&live);
        assert_eq!(
            (&skipped["status"], &skipped["reason"]),
            (&json!("skipped"), &json!("budget"))
        );
    }
    let inbox = live.json(&["notifications", "--json"], &[])["data"].to_string();
    let said = "scout has spent its weekly budget";
    assert_eq!(inbox.matches(said).count(), 1, "{inbox}");
    let plan = live.json(&["automations", "plan", "watch", "--json"], &[])["data"].clone();
    let revision = plan["revision"].as_str().unwrap();
    let run = [
        "automations",
        "run",
        "watch",
        "--revision",
        revision,
        "--yes",
    ];
    live.json(&[&run[..], &["--json"]].concat(), &[]);
    let since = std::time::Instant::now();
    while common::bots::runs(&live)
        .as_array()
        .unwrap()
        .last()
        .unwrap()["status"]
        != "done"
    {
        assert!(
            since.elapsed().as_secs() < 20,
            "{}",
            common::bots::runs(&live)
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// A change read while the bot cannot act on it would be old once it can.
#[test]
fn past_its_budget_a_monitor_reads_no_status() {
    let live = with_claude();
    scheduled(&live);
    let rule = "{name: watch, bot: scout, when: cron, cron: '* * * * *', run: ask, prompt: Check, monitor: {source: Jenkins, scope: mobile/main, check: status, response: report}}";
    live.json(&["automations", "add", rule, "--json"], &[]);
    live.session("home0001", json!({"bot": "scout", "endedAt": OLD}));
    used(&live, &[row("home0001", &now(), SONNET)]);
    let read = || {
        let rules = live.json(&["automations", "list", "--json"], &[])["data"].clone();
        rules[0]["monitorStats"]["sourceChecks"]
            .as_u64()
            .unwrap_or_default()
    };
    set(&live, &["budgetUsdPerWeek", "1.5"]);
    let skipped = tick(&live)[0].clone();
    assert_eq!(
        (&skipped["reason"], read()),
        (&json!("budget"), 0),
        "{skipped}"
    );
    later(&live);
    set(&live, &["budgetUsdPerWeek", "0"]);
    tick(&live);
    assert_eq!(read(), 1);
}

#[test]
fn past_its_budget_a_bot_wakes_for_the_person_only() {
    let live = with_claude();
    goal(&live);
    scheduled(&live);
    live.session("home0001", json!({"bot": "scout", "endedAt": OLD}));
    used(&live, &[row("home0001", &now(), SONNET)]);
    live.json(&["bots", "heartbeat", "scout", "on", "--json"], &[]);
    assert_eq!(
        set(&live, &["budgetUsdPerWeek", "1.5"])["budgetUsdPerWeek"],
        1.5
    );
    for _ in 0..2 {
        let skipped = tick(&live)[0].clone();
        later(&live);
        assert_eq!(
            (&skipped["status"], &skipped["reason"]),
            (&json!("skipped"), &json!("budget"))
        );
    }
    let inbox = live.json(&["notifications", "--json"], &[])["data"].to_string();
    assert_eq!(
        inbox.matches("scout has spent its weekly budget").count(),
        1,
        "{inbox}"
    );
    let asked = live.json(
        &["bots", "ask", "scout", "how are the tides?", "--json"],
        &[],
    );
    assert_eq!(asked["data"]["home"], "started", "{asked}");
    let set_wrong = ["bots", "set", "scout", "budgetUsdPerWeek", "-1"];
    assert_eq!(refused(&live, &set_wrong, &[]).0, "usage");
    set(&live, &["budgetUsdPerWeek", "0"]);
    assert_ne!(tick(&live)[0]["reason"], "budget");
}
