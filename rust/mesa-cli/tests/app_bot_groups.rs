//! The app cases of groups of bots: a post, its turns in each member's own chat, and who may give work
//! to whom (ADR-0068).

use crate::common;

use common::Live;
use common::bots::{
    brief, chat, done, hook, inside, mesa, once, record, refused, turned, with_claude,
};
use serde_json::{Value, json};

/// scout, which leads, and reef in the group Launch crew.
fn crew() -> Live {
    let live = with_claude();
    done(
        &live,
        &[
            "create",
            "reef",
            "--project",
            "lantern-cove",
            "--purpose",
            "Build the charts.",
        ],
    );
    let args = [
        "groups",
        "create",
        "Launch crew",
        "--members",
        "scout,reef",
        "--rules",
        "Use metres",
    ];
    let made = done(&live, &args);
    assert_eq!(
        (&made["lead"], &made["members"]),
        (&json!("scout"), &json!(["scout", "reef"]))
    );
    live
}

fn group(live: &Live) -> Value {
    done(live, &["groups", "show", "launch crew"])
}

fn post(live: &Live, text: &str, to: &[&str]) {
    done(
        live,
        &[&["groups", "post", "Launch crew", text], to].concat(),
    );
}

/// The chat in which `bot`'s turn runs, once it was typed.
fn turn(live: &Live, bot: &str) -> String {
    let since = std::time::Instant::now();
    loop {
        let now = group(live);
        let open = now["open"].as_array().unwrap().iter();
        let mut running = open.filter(|t| t["bot"] == bot && t["state"] == "running");
        if let Some(id) = running.next().and_then(|t| t["session"].as_str()) {
            return id.to_owned();
        }
        assert!(since.elapsed().as_secs() < 60, "{bot} has no turn: {now}");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// The agent in chat `id` takes the turn typed last there and ends it with `text`.
fn say(live: &Live, id: &str, text: &str) {
    turned(live, id, "[mesa] Group turn", text);
}

/// Who said what, oldest first.
fn words(live: &Live) -> Vec<(String, String)> {
    let all = group(live)["messages"].clone();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let who = |m: &Value| {
        if m["from"] == "bot" {
            text(&m["bot"])
        } else {
            text(&m["from"])
        }
    };
    all.as_array()
        .unwrap()
        .iter()
        .map(|m| (who(m), text(&m["text"])))
        .collect()
}

#[test]
fn a_post_to_everyone_is_answered_by_each_and_the_lead_has_the_last_word() {
    let live = crew();
    post(&live, "Are we ready?", &["--to", "everyone"]);
    let reef = turn(&live, "reef");
    let kept = record(&live, &reef);
    assert_eq!(
        (&kept["bot"], &kept["botChat"], &kept["botGroup"]),
        (&json!("reef"), &json!(true), &json!("g1"))
    );
    assert!(brief(&live, &reef).contains("Build the charts."));
    say(&live, &reef, "The charts are built.");
    let scout = turn(&live, "scout");
    say(&live, &scout, "All ready.");
    let typed = once(&live, &format!("typed-{scout}"), "Everyone has answered");
    for part in [
        "Use metres",
        "The person, to everyone:",
        "reef, a bot:",
        "The charts are built.",
    ] {
        assert!(typed.contains(part), "{part}: {typed}");
    }
    let said = [
        ("person", "Are we ready?"),
        ("reef", "The charts are built."),
        ("scout", "All ready."),
    ];
    assert_eq!(
        words(&live),
        said.map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
    assert_eq!(group(&live)["open"], json!([]));
    // A group's chat is read in the group, and the next turn goes on in it.
    assert_eq!(done(&live, &["chats", "scout"])["chats"], json!([]));
    post(&live, "Thanks", &["--to", "scout"]);
    assert_eq!(turn(&live, "scout"), scout);
}

#[test]
fn a_bot_asks_another_by_name_and_gets_the_answer() {
    let live = crew();
    post(&live, "Are the charts built?", &[]);
    let scout = turn(&live, "scout");
    say(&live, &scout, "I ask.\n@reef are they?");
    let reef = turn(&live, "reef");
    say(&live, &reef, "They are.");
    assert_eq!(turn(&live, "scout"), scout);
    let typed = once(&live, &format!("typed-{scout}"), "have answered");
    assert!(typed.contains("They are."), "{typed}");
    assert!(once(&live, &format!("typed-{reef}"), "asked you").contains("scout, a bot, asked you"));
}

#[test]
fn a_paused_bot_does_not_answer_and_a_stop_ends_the_rest() {
    let live = crew();
    done(&live, &["pause", "reef"]);
    post(&live, "Ready?", &["--to", "everyone"]);
    let scout = turn(&live, "scout");
    let said = words(&live);
    assert_eq!(
        said[1],
        (
            "mesa".to_owned(),
            "reef did not answer: it is paused".to_owned()
        )
    );
    done(&live, &["groups", "stop", "Launch crew"]);
    assert_eq!(group(&live)["open"], json!([]));
    say(&live, &scout, "@reef late");
    assert_eq!(words(&live).len(), 2);
    done(&live, &["groups", "remove", "Launch crew"]);
    assert!(record(&live, &scout)["archivedAt"].is_string());
    assert_eq!(done(&live, &["groups"])["groups"], json!([]));
}

#[test]
fn a_post_names_several_and_what_is_worked_on_there_shows_in_the_group() {
    let live = crew();
    post(&live, "You two?", &["--to", "scout, @reef"]);
    let (scout, reef) = (turn(&live, "scout"), turn(&live, "reef"));
    say(&live, &reef, "Yes.");
    assert_eq!(group(&live)["messages"][0]["to"], json!(["scout", "reef"]));
    let env = inside(&scout);
    let add = |title| ["bots", "items", "add", "scout", title, "--done", "Merged"];
    let n = mesa(&live, &add("Tide chart"), &env)["number"].to_string();
    let hand = ["bots", "items", "hand", &n, "--to", "reef"];
    mesa(&live, &[&hand[..], &["--note", "In metres"]].concat(), &env);
    // What scout does in its own chat is not the group's.
    let (home, _) = chat(&live);
    mesa(&live, &add("Its own"), &inside(&home));
    let now = group(&live);
    let items = now["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{now}");
    assert_eq!(
        (&items[0]["title"], &items[0]["bot"]),
        (&json!("Tide chart"), &json!("reef"))
    );
    let handed = now["activity"].as_array().unwrap().iter();
    let handed: Vec<_> = handed.filter(|e| e["kind"] == "handed").collect();
    assert_eq!(
        (&handed[0]["who"], &handed[0]["bot"], &handed[0]["text"]),
        (&json!("scout"), &json!("reef"), &json!("In metres"))
    );
}

#[test]
fn a_new_chat_starts_with_nothing_said_and_one_bot_can_be_stopped_alone() {
    let live = crew();
    post(&live, "First", &[]);
    let first = turn(&live, "scout");
    say(&live, &first, "Done.");
    done(
        &live,
        &["groups", "set", "Launch crew", "replies", "everyone"],
    );
    let chat = done(&live, &["groups", "chat", "Launch crew"]);
    let id = chat["chat"].as_str().unwrap();
    assert!(id.ends_with("~2") && chat["id"] != *id, "{chat}");
    done(&live, &["groups", "post", id, "Ready?\nAll of you"]);
    let now = || done(&live, &["groups", "show", id]);
    assert_eq!(now()["messages"][0]["to"], json!(["everyone"]));
    assert_eq!(now()["messages"].as_array().unwrap().len(), 1);
    assert_eq!(words(&live).len(), 2);
    done(&live, &["groups", "stop", id, "--bot", "reef"]);
    let said = now();
    assert_eq!(
        said["messages"][1]["text"], "reef did not answer: you stopped it",
        "{said}"
    );
    let row = &done(&live, &["groups"])["groups"][0];
    assert_eq!(row["chats"][1]["title"], "Ready?");
    assert_eq!(row["last"]["chat"], *id);
    done(&live, &["groups", "remove", "Launch crew"]);
    refused(&live, &["bots", "groups", "show", id], &[]);
    // What its sessions did never shows in a later group.
    let next = ["groups", "create", "Night crew", "--members", "scout,reef"];
    assert_eq!(done(&live, &next)["id"], "g2");
}

#[test]
fn only_a_shared_group_lets_a_bot_hand_its_item_to_another() {
    let live = crew();
    let (home, _) = chat(&live);
    hook(&live, &home, "Stop");
    let env = inside(&home);
    let post = ["bots", "groups", "post", "Launch crew", "Approved"];
    assert!(refused(&live, &post, &env).1.contains("is the person's"));
    let add = [
        "bots",
        "items",
        "add",
        "scout",
        "Tide chart",
        "--done",
        "Merged",
    ];
    let n = mesa(&live, &add, &env)["number"].to_string();
    let hand = ["bots", "items", "hand", &n, "--to", "reef"];
    assert_eq!(mesa(&live, &hand, &env)["handed"]["to"], "reef");
    // Its memory stays closed.
    assert!(
        refused(&live, &["bots", "memory", "reef"], &env)
            .1
            .contains("cannot act on another bot")
    );
    done(&live, &["items", "hand", &n, "--to", "scout"]);
    done(&live, &["groups", "remove", "Launch crew"]);
    assert!(
        refused(&live, &hand, &env)
            .1
            .contains("cannot give work to reef")
    );
}
