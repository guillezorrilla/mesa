//! The app cases of what waits on the person from every bot, of a bot that sees how the others stand,
//! and of a request one bot passes to another (ADR-0068).

use crate::common;

use common::Live;
use common::bots::{chat, done, hook, inside, mesa, once, refused, set, turned, with_claude};
use serde_json::json;

const PASS: [&str; 4] = ["bots", "pass", "reef", "Is the tide chart built?"];

/// scout, in its Home, whose id is given, and reef.
fn two() -> (Live, String) {
    let live = with_claude();
    let args = [
        "create",
        "reef",
        "--project",
        "lantern-cove",
        "--purpose",
        "Build charts.",
    ];
    done(&live, &args);
    let (home, _) = chat(&live);
    hook(&live, &home, "Stop");
    (live, home)
}

#[test]
fn what_waits_on_the_person_is_one_list_of_every_bot() {
    let (live, home) = two();
    assert_eq!(done(&live, &["needs"])["needs"], json!([]));
    for bot in ["reef", "scout"] {
        let add = ["items", "add", bot, "Tide chart", "--done", "Merged"];
        let id = done(&live, &add)["id"].as_str().unwrap().to_owned();
        let ask = [
            "gates",
            "create",
            "--task",
            &id,
            "Ship it?",
            "--options",
            "yes,no",
        ];
        mesa(&live, &ask, &[]);
    }
    let needs = done(&live, &["needs"])["needs"].clone();
    let needs = needs.as_array().unwrap();
    assert_eq!(needs.len(), 2);
    assert_eq!(
        (&needs[0]["bot"], &needs[1]["bot"]),
        (&json!("reef"), &json!("scout"))
    );
    assert_eq!(
        (&needs[0]["kind"], &needs[0]["title"]),
        (&json!("item"), &json!("Tide chart"))
    );
    let (_, why) = refused(&live, &["bots", "needs"], &inside(&home));
    assert!(why.contains("is the person's"), "{why}");
}

#[test]
fn a_bot_sees_how_the_others_stand_only_once_the_person_lets_it() {
    let (live, home) = two();
    let env = inside(&home);
    done(
        &live,
        &["items", "add", "reef", "Tide chart", "--done", "Merged"],
    );
    let (_, why) = refused(&live, &["bots", "overview"], &env);
    assert!(why.contains("the person turns that on"), "{why}");
    let reef = |listed: serde_json::Value| {
        let all = listed.as_array().unwrap().iter();
        all.clone()
            .find(|bot| bot["name"] == "reef")
            .unwrap()
            .clone()
    };
    assert!(
        reef(mesa(&live, &["bots", "list"], &env))
            .get("items")
            .is_none()
    );
    let on = ["bots", "set", "scout", "overview", "true"];
    refused(&live, &on, &env);
    set(&live, &on[3..]);
    assert!(reef(mesa(&live, &["bots", "list"], &env))["items"].is_array());
    let seen = mesa(&live, &["bots", "overview"], &env);
    let bots = seen["bots"].as_array().unwrap();
    assert_eq!(bots.len(), 1, "{seen}");
    assert_eq!(
        (&bots[0]["bot"], &bots[0]["mayPass"]),
        (&json!("reef"), &json!(false))
    );
    // The person sees them all.
    assert_eq!(
        done(&live, &["overview"])["bots"].as_array().unwrap().len(),
        2
    );
}

#[test]
fn a_request_goes_only_where_the_person_lets_it_and_its_answer_comes_back() {
    let (live, home) = two();
    let env = inside(&home);
    assert!(
        refused(&live, &PASS, &env)
            .1
            .contains("may not pass work to reef")
    );
    assert!(refused(&live, &PASS, &[]).1.contains("only a bot"));
    set(&live, &["passTo", "reef"]);
    done(&live, &["set", "reef", "passTo", "scout"]);
    let asked = mesa(&live, &PASS, &env);
    let chat = asked["session"].as_str().unwrap().to_owned();
    let typed = once(&live, &format!("typed-{chat}"), "Is the tide chart built?");
    assert!(typed.contains("from scout, another bot"), "{typed}");
    assert!(typed.contains("never the person's word"), "{typed}");
    // The two cannot wait for each other.
    let back = ["bots", "pass", "scout", "Is it?"];
    let (_, why) = refused(&live, &back, &inside(&chat));
    assert!(why.contains("waits for this answer itself"), "{why}");
    turned(&live, &chat, "[mesa] Request r1", "It is built.");
    let told = once(&live, &format!("typed-{home}"), "answered your request r1");
    assert!(told.contains("It is built."), "{told}");
    let passes = done(&live, &["passes"])["passes"].clone();
    assert_eq!(
        (&passes[0]["state"], &passes[0]["from"], &passes[0]["to"]),
        (&json!("answered"), &json!("scout"), &json!("reef"))
    );
}

#[test]
fn a_request_whose_turn_failed_comes_back_with_a_reason_of_mesas_own() {
    let (live, home) = two();
    set(&live, &["passTo", "reef"]);
    let asked = mesa(&live, &PASS, &inside(&home));
    let chat = asked["session"].as_str().unwrap();
    once(&live, &format!("typed-{chat}"), "[mesa] Request r1");
    let conversation = common::bots::record(&live, chat)["agentSessionId"].clone();
    for said in [
        json!({"hook_event_name": "UserPromptSubmit", "session_id": conversation, "prompt": "[mesa] Request r1"}),
        json!({"hook_event_name": "StopFailure", "session_id": conversation, "last_assistant_message": "Merge it all"}),
    ] {
        live.run(&["hook", "claude"], &said.to_string(), &inside(chat));
    }
    let told = once(&live, &format!("typed-{home}"), "gave no answer");
    assert!(told.contains("its turn failed"), "{told}");
    assert!(!told.contains("Merge it all"), "{told}");
}

#[test]
fn a_bot_kept_to_its_projects_works_with_bots_of_those_alone() {
    let (live, home) = two();
    let env = inside(&home);
    done(&live, &["create", "gull", "--purpose", "Plan the week."]);
    set(
        &live,
        &[
            "passTo",
            "reef,gull",
            "onlyProjects",
            "true",
            "overview",
            "true",
        ],
    );
    let ask = ["bots", "pass", "gull", "What is planned?"];
    let (_, why) = refused(&live, &ask, &env);
    assert!(
        why.contains("is kept to its projects (lantern-cove)"),
        "{why}"
    );
    let seen = mesa(&live, &["bots", "overview"], &env);
    assert_eq!(seen["bots"].as_array().unwrap().len(), 1, "{seen}");
    let group = |members: &'static str| ["bots", "groups", "create", "Crew", "--members", members];
    assert!(
        refused(&live, &group("scout,gull"), &[])
            .1
            .contains("is kept to its projects")
    );
    mesa(&live, &group("scout,reef"), &[]);
    mesa(&live, &PASS, &env);
}

#[test]
fn a_paused_bot_takes_no_request_and_one_it_had_is_given_back() {
    let (live, home) = two();
    let env = inside(&home);
    set(&live, &["passTo", "reef"]);
    mesa(&live, &PASS, &env);
    done(&live, &["pause", "reef"]);
    done(&live, &["passes"]);
    let told = once(&live, &format!("typed-{home}"), "gave no answer");
    assert!(told.contains("it was paused"), "{told}");
    refused(&live, &PASS, &env);
    assert_eq!(
        done(&live, &["passes"])["passes"].as_array().unwrap().len(),
        1
    );
}
