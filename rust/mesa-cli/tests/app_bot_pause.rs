//! The app cases of pausing, resuming and starting a bot over (ADR-0039).

use crate::common;

use common::bots::{
    chat, hook, inside, later, once, record, refused, scheduled, scout, tick, with_claude,
};
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn bots_pause_help() {
    case("bots-pause-help", &["bots", "pause", "--help"], 0);
}

/// The result of one bot's `pause` or `resume`.
fn one(live: &Live, args: &[&str]) -> Value {
    let said = live.json(&[args, &["--json"]].concat(), &[]);
    let item = said["data"]["items"][0].clone();
    assert_eq!(item["ok"], true, "{said}");
    item["result"].clone()
}

fn show(live: &Live) -> Value {
    live.json(&["bots", "show", "scout", "--json"], &[])["data"].clone()
}

/// A worker of the Home `home` on a task of its plan: the worker's id and the task's.
fn worker(live: &Live, home: &str, spec: &str) -> (String, String) {
    let env = inside(home);
    let task = live.json(&["tasks", "create", spec, "--json"], &env)["data"]["id"].clone();
    let task = task.as_str().unwrap().to_owned();
    let args = [
        "worker",
        "lantern-cove",
        "--task",
        &task,
        "--full",
        "--json",
    ];
    let made = live.json(&args, &env);
    let id = made["data"]["worker"]["id"].as_str();
    (id.unwrap_or_else(|| panic!("{made}")).to_owned(), task)
}

#[test]
fn a_paused_bot_starts_nothing_and_gets_what_waited_in_order() {
    let live = with_claude();
    let (home, _) = chat(&live);
    live.session("mine0001", json!({}));
    hook(&live, &home, "UserPromptSubmit");
    let (other, _) = worker(&live, &home, "count the boats");

    let paused = one(&live, &["bots", "pause", "scout"]);
    assert_eq!(
        paused["stopped"],
        json!([{"session": home, "what": "turn"}])
    );
    assert_eq!(paused["running"][0]["id"], other.as_str(), "{paused}");
    assert!(record(&live, &other).get("endedAt").is_none());

    hook(&live, &home, "Stop");
    let (status, out, err) = live.run(
        &["chat", &home, "--action", "--json"],
        r#"{"id":"goal-1","action":"remind","text":"Check progress"}"#,
        &[],
    );
    assert_ne!(status, Some(0));
    assert!(out.contains("scout is paused"), "{out} {err}");
    // Held however it is sent, and the sender is told.
    let asked = live.json(&["bots", "ask", "scout", "first", "--json"], &[])["data"].clone();
    assert_eq!(
        (&asked["sent"], &asked["waiting"]),
        (&json!(false), &json!("paused"))
    );
    let (_, said, _) = live.run(&["send", &home, "second"], "", &inside("mine0001"));
    assert!(said.contains("scout is paused"), "{said}");
    let blocked = ["bots", "ask", "scout", "run rm -rf / now"];
    assert_eq!(refused(&live, &blocked, &[]).0, "guardrail_blocked");
    let shown = show(&live);
    assert!(shown["paused"]["at"].is_string() && shown["paused"].get("waiting").is_none());
    let waiting = shown["waiting"].as_array().unwrap();
    let of = |i: usize| {
        (
            waiting[i]["kind"].clone(),
            waiting[i]["text"].clone(),
            waiting[i]["from"].clone(),
        )
    };
    assert_eq!(waiting.len(), 2, "{shown}");
    assert_eq!(of(0), (json!("message"), json!("first"), json!("person")));
    assert_eq!(
        of(1),
        (json!("message"), json!("second"), json!("mine0001"))
    );
    let typed = format!("typed-{home}");
    assert!(!live.read(&typed).contains("first"));

    let resumed = one(&live, &["bots", "resume", "scout"]);
    assert_eq!(resumed["delivered"], 2);
    let typed = once(&live, &typed, "second");
    let at = |text: &str| {
        typed
            .find(text)
            .unwrap_or_else(|| panic!("no {text}: {typed}"))
    };
    assert!(at("your own turn") < at("first") && at("first") < at("from session mine0001"));
    assert!(at("from session mine0001") < at("second"));
    let shown = show(&live);
    assert!(
        shown.get("paused").is_none() && shown["waiting"] == json!([]),
        "{shown}"
    );
    assert_eq!(one(&live, &["bots", "resume", "scout"])["resumed"], false);
}

#[test]
fn pausing_with_stop_workers_makes_their_tasks_ready_again() {
    let live = with_claude();
    let (home, _) = chat(&live);
    let (busy, task) = worker(&live, &home, "count the boats");
    let (asks, kept) = worker(&live, &home, "draw the chart");
    hook(&live, &busy, "UserPromptSubmit");
    hook(&live, &asks, "PermissionRequest");
    let paused = one(&live, &["bots", "pause", "scout", "--stop-workers"]);
    assert_eq!(
        paused["stopped"],
        json!([{"session": busy, "what": "worker", "task": task}]),
        "{paused}"
    );
    assert!(record(&live, &busy)["endedAt"].is_string());
    assert!(record(&live, &asks).get("endedAt").is_none());
    let state =
        |id: &str| live.json(&["tasks", "show", id, "--json"], &[])["data"]["state"].clone();
    assert_eq!(
        (state(&task), state(&kept)),
        (json!("ready"), json!("running"))
    );
    one(&live, &["bots", "resume", "scout"]);
    let typed = once(&live, &format!("typed-{home}"), &task);
    assert!(
        typed.contains(&format!("your worker {busy}; its task {task} is ready")),
        "{typed}"
    );
}

#[test]
fn a_paused_bots_rule_has_one_waiting_run() {
    let live = with_claude();
    scheduled(&live);
    let rule = "{name: tides, when: cron, cron: '* * * * *', run: ask, bot: scout, prompt: 'Read the tides'}";
    live.json(&["automations", "add", rule, "--json"], &[]);
    one(&live, &["bots", "pause", "scout"]);
    let waits = tick(&live);
    assert_eq!(waits[0]["status"], "queued");
    assert!(
        waits[0]["reason"]
            .as_str()
            .unwrap()
            .contains("scout is paused"),
        "{waits}"
    );
    later(&live);
    tick(&live);
    let waiting = show(&live)["waiting"].clone();
    assert_eq!(waiting.as_array().unwrap().len(), 1, "{waiting}");
    assert_eq!(
        (
            &waiting[0]["kind"],
            &waiting[0]["from"],
            &waiting[0]["text"]
        ),
        (&json!("run"), &json!("tides"), &json!("Read the tides"))
    );
    assert_eq!(one(&live, &["bots", "resume", "scout"])["runs"], 1);
    assert_eq!(tick(&live)[0]["status"], "done");
}

#[test]
fn pausing_several_bots_answers_for_each() {
    let live = Live::new();
    scout(&live);
    let args = ["bots", "pause", "scout", "nobody", "Scout", "--json"];
    let (status, out, _) = live.run(&args, "", &[]);
    assert_eq!(status, Some(2));
    let said: Value = serde_json::from_str(&out).unwrap();
    let items = said["data"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "{said}");
    assert_eq!(items[0]["result"]["stopped"], json!([]));
    assert_eq!(items[1]["error"]["code"], "not_found");
}

#[test]
fn a_fresh_start_archives_the_home_and_keeps_its_workers() {
    let live = with_claude();
    let (home, _) = chat(&live);
    let (other, _) = worker(&live, &home, "count the boats");
    hook(&live, &home, "UserPromptSubmit");
    let (code, message) = refused(&live, &["bots", "fresh", "scout"], &[]);
    assert!(
        code == "usage" && message.contains("in the middle of a turn"),
        "{message}"
    );
    hook(&live, &home, "Stop");
    let queued =
        json!([{"id": "q1", "session": home, "text": "later", "at": "2026-01-01T10:00:00.000Z"}]);
    let queue = ".mesa/default/phone-queue.json";
    live.write(queue, &queued.to_string());
    let (_, message) = refused(&live, &["bots", "fresh", "scout"], &[]);
    assert!(message.contains("messages queued"), "{message}");
    std::fs::remove_file(live.home.join(queue)).unwrap();
    let fresh = live.json(&["bots", "fresh", "scout", "--json"], &[])["data"].clone();
    assert_eq!(fresh["archived"], home.as_str());
    let new = fresh["session"].as_str().unwrap().to_owned();
    assert!(record(&live, &home)["archivedAt"].is_string());
    let goal = record(&live, &new)["goal"].as_str().unwrap().to_owned();
    assert!(goal.contains("Watch the tide tables."), "{goal}");
    let shown = show(&live);
    assert_eq!(shown["home"], new.as_str());
    let sessions = shown["sessions"].as_array().unwrap();
    assert!(
        sessions.iter().any(|s| s["id"] == other.as_str()),
        "{shown}"
    );

    one(&live, &["bots", "pause", "scout"]);
    live.json(&["bots", "ask", "scout", "later", "--json"], &[]);
    let (_, message) = refused(&live, &["bots", "fresh", "scout"], &[]);
    assert!(message.contains("messages waiting"), "{message}");
    let again = live.json(&["bots", "fresh", "scout", "--stop", "--json"], &[])["data"].clone();
    one(&live, &["bots", "resume", "scout"]);
    let newest = again["session"].as_str().unwrap();
    assert_eq!(once(&live, &format!("typed-{newest}"), "later"), "later\n");
}

#[test]
fn only_the_person_pauses_a_bot() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    for what in ["pause", "resume", "fresh"] {
        let (code, message) = refused(&live, &["bots", what, "scout"], &inside("home0001"));
        assert!(
            code == "usage" && message.contains("is the person's"),
            "{message}"
        );
    }
}
