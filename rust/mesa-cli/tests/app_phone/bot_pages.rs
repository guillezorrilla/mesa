//! What the phone reads of a bot, its Schedule and its memory, and the groups of bots: read, written to
//! and stopped, and each refused (ADR-0039, ADR-0068).

use serde_json::{Value, json};

use super::bots::{bot, error, key, result};
use crate::common::bots::{
    LEDGER, crew, done, goal, group, inside, mesa, scheduled, turn, turned, with_claude,
};
use crate::common::phone::Phone;

#[test]
fn a_schedule_says_what_runs_next_and_how_it_went_and_nothing_next_while_paused() {
    let live = with_claude();
    let rule = json!({"name": "tides", "project": "lantern-cove", "when": "cron", "cron": "0 9 * * *",
        "run": "ask", "bot": "scout", "prompt": "Read the tides"});
    let rule = mesa(&live, &["automations", "add", &rule.to_string()], &[]);
    done(
        &live,
        &[
            "waits",
            "add",
            "scout",
            "Look again",
            "--at",
            "2031-01-02 09:00",
        ],
    );
    let run = |n: u32, status: &str| {
        json!({"id": format!("01J0000000000000000000000{n}"), "status": status,
        "rule": rule, "reason": "the log is empty",
        "trigger": {"kind": "cron", "value": "0 9 * * *", "at": format!("2026-01-0{n}T09:00:00.000Z")}})
    };
    let ledger = json!({"installed": true, "observations": {}, "observedAt": "2026-01-01T10:00:00.000Z",
        "runs": [run(1, "done"), run(2, "failed"), run(3, "queued")]});
    live.write(LEDGER, &ledger.to_string());
    let mut phone = Phone::connect(&live);
    let id = bot(&mut phone)["id"].clone();
    let read = |phone: &mut Phone| phone.call(json!({"method": "bot-schedule", "bot": id}));

    let shown = read(&mut phone);
    let tides = shown["rules"][0].clone();
    assert_eq!(
        (&shown["paused"], &shown["installed"], &shown["aimed"]),
        (&json!(false), &json!(true), &json!(false))
    );
    assert_eq!(
        (&tides["name"], &tides["on"], &tides["when"]),
        (
            &json!("tides"),
            &json!(true),
            &json!("Every day at 9:00 AM")
        )
    );
    assert!(tides["next"].is_string(), "{shown}");
    let went: Vec<&Value> = (tides["runs"].as_array().unwrap().iter())
        .map(|run| &run["status"])
        .collect();
    assert_eq!(went, ["failed", "done"], "one still to run has not gone");
    assert_eq!(tides["last"]["reason"], "the log is empty");
    assert_eq!(shown["waits"][0]["note"], "Look again");
    assert_eq!(shown["look"]["every"], "off");

    // A check-in left on with no goal at work wakes nothing; with one it does.
    goal(&live);
    done(&live, &["checkins", "scout", "--daily", "on"]);
    done(&live, &["look", "schedule", "scout", "morning"]);
    let daily = |shown: &Value| {
        let mut rules = shown["rules"].as_array().unwrap().iter();
        rules
            .find(|rule| rule["preset"] == "daily")
            .unwrap()
            .clone()
    };
    let shown = read(&mut phone);
    assert!(
        daily(&shown)["next"].is_string() && shown["look"]["next"].is_string(),
        "{shown}"
    );

    done(&live, &["pause", "scout"]);
    let shown = read(&mut phone);
    assert_eq!(shown["paused"], true);
    for next in [
        &shown["rules"][0]["next"],
        &daily(&shown)["next"],
        &shown["look"]["next"],
    ] {
        assert!(next.is_null(), "{shown}");
    }
    assert_eq!(daily(&shown)["on"], true);
}

#[test]
fn a_bots_purpose_and_memory_are_read_whole() {
    let live = with_claude();
    scheduled(&live);
    done(&live, &["remember", "scout", "Heights are in metres"]);
    done(&live, &["memory", "upkeep", "scout", "nightly"]);
    let mut phone = Phone::connect(&live);
    let id = bot(&mut phone)["id"].clone();
    let read = |phone: &mut Phone| phone.call(json!({"method": "bot-memory", "bot": id}));
    let shown = read(&mut phone);
    assert_eq!(shown["purpose"], "Watch the tide tables.");
    let line = &shown["lines"][0];
    assert_eq!(
        (&line["text"], &line["fits"]),
        (&json!("Heights are in metres"), &json!(true))
    );
    assert_eq!(shown["upkeep"]["every"], "nightly");
    assert!(shown["upkeep"]["next"].is_string(), "{shown}");
    done(&live, &["pause", "scout"]);
    assert!(read(&mut phone)["upkeep"]["next"].is_null());
}

#[test]
fn a_group_is_read_written_to_once_and_stopped_from_the_phone() {
    let live = crew();
    let mut phone = Phone::connect(&live);
    let listed = phone.call(json!({"method": "bots"}))["groups"][0].clone();
    assert_eq!(
        (
            &listed["id"],
            &listed["name"],
            &listed["members"],
            &listed["working"]
        ),
        (
            &json!("g1"),
            &json!("Launch crew"),
            &json!(["scout", "reef"]),
            &json!([])
        )
    );
    let show = |phone: &mut Phone| phone.call(json!({"method": "bot-group", "id": "g1"}));
    let member = |shown: &Value, name: &str| {
        let mut all = shown["members"].as_array().unwrap().iter();
        all.find(|m| m["name"] == name).unwrap().clone()
    };
    assert_eq!(member(&show(&mut phone), "reef")["state"], "idle");

    let post = |text: &str, to: &str, of: &str| json!({"method": "bot-group-post", "id": "g1", "text": text, "to": to, "key": key(of)});
    for _ in 0..2 {
        let said = result(phone.slow(post("Are the charts built?", "reef", "a")));
        assert_eq!(said, json!({"status": "sent"}));
    }
    assert_eq!(group(&live)["messages"].as_array().unwrap().len(), 1);
    let chat = turn(&live, "reef");
    let shown = show(&mut phone);
    let reef = member(&shown, "reef");
    assert_eq!(
        (&reef["state"], &reef["session"]),
        (&json!("working"), &json!(chat))
    );
    assert_eq!(shown["open"], 1);
    turned(&live, &chat, "[mesa] Group turn", "They are built.");
    let shown = show(&mut phone);
    let messages = shown["messages"].as_array().unwrap();
    let mut fields = messages
        .iter()
        .flat_map(|m| m.as_object().unwrap().values());
    assert!(
        fields.all(|field| !field.is_null()),
        "the phone reads no null: {shown}"
    );
    let last = messages.last().unwrap().clone();
    assert_eq!(
        (&last["bot"], &last["text"]),
        (&json!("reef"), &json!("They are built."))
    );

    result(phone.slow(post("And now?", "everyone", "b")));
    turn(&live, "reef");
    let stop = json!({"method": "bot-group-stop", "id": "g1"});
    let stopped = result(phone.slow(stop));
    assert!(stopped["stopped"].as_u64() > Some(0), "{stopped}");
    assert_eq!(show(&mut phone)["open"], 0);
}

#[test]
fn a_member_that_asks_opens_its_item_and_one_that_could_not_be_stopped_is_named() {
    let live = crew();
    done(
        &live,
        &["groups", "post", "Launch crew", "Build it", "--to", "reef"],
    );
    let chat = turn(&live, "reef");
    let env = inside(&chat);
    let add = [
        "bots",
        "items",
        "add",
        "reef",
        "Tide chart",
        "--done",
        "It is so",
    ];
    let item = mesa(&live, &add, &env);
    let ask = [
        "gates",
        "create",
        "--task",
        item["id"].as_str().unwrap(),
        "Which unit?",
        "--options",
        "metres,feet",
    ];
    mesa(&live, &ask, &env);
    let mut phone = Phone::connect(&live);
    let shown = phone.call(json!({"method": "bot-group", "id": "g1"}));
    let reef = &shown["members"][1];
    assert_eq!(
        (&reef["state"], &reef["need"]["id"], &reef["need"]["number"]),
        (&json!("needs-you"), &item["id"], &item["number"])
    );

    // Its host does not answer.
    std::fs::remove_file(live.home.join(format!(".mesa/default/hosts/{chat}.sock"))).unwrap();
    let stopped = result(phone.slow(json!({"method": "bot-group-stop", "id": "g1"})));
    assert_eq!(stopped["stopped"], 1);
    let warning = stopped["warning"].as_str().unwrap();
    assert!(warning.starts_with("reef was not stopped: "), "{warning}");
}

#[test]
fn a_group_whose_log_does_not_read_says_so_and_leaves_the_bots() {
    let live = crew();
    live.write(".mesa/default/bot-groups/g1.json", "{\"messages\": [");
    let mut phone = Phone::connect(&live);
    let listed = phone.call(json!({"method": "bots"}));
    assert_eq!(listed["bots"].as_array().unwrap().len(), 2);
    assert_eq!(listed["groups"], json!([]));
    let shown = phone.response(json!({"method": "bot-group", "id": "g1"}));
    assert!(error(shown).contains("does not read"));
}

#[test]
fn what_the_phone_may_not_do_with_a_page_or_a_group_is_refused_or_never_answered() {
    let live = crew();
    let mut phone = Phone::connect(&live);
    let id = bot(&mut phone)["id"].clone();
    let post = |id: &str, to: &str, of: &str| json!({"method": "bot-group-post", "id": id, "text": "Hi", "to": to, "key": key(of)});
    let stop = json!({"method": "bot-group-stop", "id": "g1"});
    let said = |live: &_| group(live)["messages"].as_array().unwrap().len();

    // Changes that are the Mac's alone are not on the list, and a call sealed by another key is not
    // the paired phone's: neither gets an answer or does a thing.
    for name in [
        "bot-schedule-set",
        "bot-memory-edit",
        "bot-remember",
        "bot-heartbeat",
        "bot-group-set",
        "bot-group-create",
        "bot-group-remove",
    ] {
        phone.ask(
            "phoneToMacKey",
            json!({"method": name, "bot": id, "id": "g1"}),
        );
    }
    for act in [
        post("g1", "reef", "a"),
        stop.clone(),
        json!({"method": "bot-schedule", "bot": id}),
        json!({"method": "bot-memory", "bot": id}),
        json!({"method": "bot-group", "id": "g1"}),
    ] {
        phone.ask("macToPhoneKey", act);
    }
    // The next answer is this call's own.
    assert_eq!(bot(&mut phone)["id"], id);
    assert_eq!(said(&live), 0);

    for method in ["bot-schedule", "bot-memory"] {
        let none = phone.response(json!({"method": method, "bot": "b-none"}));
        assert!(error(none).contains("no longer on the Mac"));
    }
    for none in [
        json!({"method": "bot-group", "id": "g9"}),
        json!({"method": "bot-group-stop", "id": "g9"}),
        post("g9", "reef", "b"),
    ] {
        assert!(error(phone.slow(none)).contains("no group"));
    }
    assert!(error(phone.slow(post("g1", "gull", "c"))).contains("gull is not in Launch crew"));
    let other = json!({"method": "bot-group-stop", "id": "g1", "bot": "gull"});
    assert!(error(phone.slow(other)).contains("gull"));

    // What a managed profile turns off is off here too.
    live.managed(json!({"bots": {"enabled": false}}));
    assert!(error(phone.slow(post("g1", "reef", "d"))).contains("turned off"));
    assert_eq!(said(&live), 0);
}
