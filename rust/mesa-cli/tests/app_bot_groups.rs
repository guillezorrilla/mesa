//! The app cases of groups of bots: a post, its turns in each member's own chat, and who may give work
//! to whom (ADR-0067).

use crate::common;

use common::Live;
use common::bots::{
    brief, chat, done, hook, inside, mesa, once, record, refused, started, with_claude,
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
    started(live, id);
    let typed = once(live, &format!("typed-{id}"), "[mesa] Group turn");
    let prompt = typed.rfind("[mesa] Group turn").map(|at| &typed[at..]);
    event(
        live,
        id,
        "UserPromptSubmit",
        json!({"prompt": prompt.unwrap()}),
    );
    event(live, id, "Stop", json!({"last_assistant_message": text}));
}

fn event(live: &Live, id: &str, event: &str, more: Value) {
    let mut said =
        json!({"hook_event_name": event, "session_id": record(live, id)["agentSessionId"]});
    said.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    let (status, out, err) = live.run(&["hook", "claude"], &said.to_string(), &inside(id));
    assert_eq!(status, Some(0), "{out}{err}");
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
