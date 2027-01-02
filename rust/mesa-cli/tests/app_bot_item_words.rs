//! The app cases of a bot's item commented on, found by its words and handed over (ADR-0039).

use crate::common;

use common::Live;
use common::bots::{chat, done, hook, inside, mesa, once, refused, with_claude};
use serde_json::{Value, json};

fn item(live: &Live, title: &str) -> String {
    let added = done(
        live,
        &["items", "add", "scout", title, "--done", "It is so"],
    );
    added["number"].to_string()
}

fn shown(live: &Live, n: &str) -> Value {
    done(live, &["items", "show", n])
}

fn kinds(item: &Value) -> Vec<&str> {
    let all = item["activity"].as_array().unwrap().iter();
    all.filter_map(|e| e["kind"].as_str()).collect()
}

fn id(data: &Value) -> String {
    data.as_str().unwrap_or_else(|| panic!("{data}")).to_owned()
}

#[test]
fn a_comment_wakes_the_bot_in_the_chat_the_item_belongs_to() {
    let live = with_claude();
    let (home, _) = chat(&live);
    hook(&live, &home, "Stop");
    let n = item(&live, "Pay button");
    let said = done(
        &live,
        &["items", "comment", &n, "Use metres\nin the table too"],
    );
    assert_eq!(
        (&said["comment"]["as"], &said["comment"]["session"]),
        (&json!("message"), &json!(home))
    );
    let typed = once(&live, &format!("typed-{home}"), "table too");
    assert!(typed.contains(&format!("Comment on item #{n}")) && !typed.contains("Pay button"));
    let kept = shown(&live, &n);
    assert_eq!(
        kept["activity"].as_array().unwrap().last().unwrap()["text"],
        "Use metres\nin the table too"
    );
    assert_eq!(kept["unread"], false);

    // One from a separate chat is told there.
    let boats = id(&done(&live, &["chats", "start", "scout", "Count the boats"])["session"]);
    hook(&live, &boats, "Stop");
    let add = [
        "bots", "items", "add", "scout", "Boats", "--done", "Counted",
    ];
    let of_chat = mesa(&live, &add, &inside(&boats))["number"].to_string();
    let said = done(&live, &["items", "comment", &of_chat, "Only the red ones"]);
    assert_eq!(said["comment"]["session"], boats.as_str());

    // Its own session only notes one, and another bot's may not.
    let note = ["bots", "items", "comment", &n, "Read the old table"];
    assert_eq!(mesa(&live, &note, &inside(&home))["comment"]["as"], "note");
    done(&live, &["create", "reef", "--purpose", "Watch the reef."]);
    let reef = id(&done(&live, &["chat", "reef"])["id"]);
    assert_eq!(refused(&live, &note, &inside(&reef)).0, "usage");

    // Paused, it gets each in its own chat on resume.
    done(&live, &["pause", "scout"]);
    let held = done(&live, &["items", "comment", &of_chat, "And the blue"]);
    assert_eq!(held["comment"]["waiting"], "paused");
    done(&live, &["resume", "scout"]);
    assert!(once(&live, &format!("typed-{boats}"), "And the blue").contains("And the blue"));

    done(&live, &["items", "close", &n]);
    let args = ["bots", "items", "comment", &n, "More"];
    assert!(refused(&live, &args, &[]).1.contains("is closed"));
}

#[test]
fn a_comment_answers_what_the_item_asks() {
    let live = with_claude();
    let (home, _) = chat(&live);
    hook(&live, &home, "Stop");
    let n = item(&live, "Pay button");
    let task = id(&shown(&live, &n)["id"]);
    let ask = [
        "gates",
        "create",
        "--task",
        &task,
        "Which unit?",
        "--options",
        "metres,feet",
    ];
    mesa(&live, &ask, &inside(&home));
    let words = "Metres, and say so in the header of every column that has a height in it, please";
    let said = done(&live, &["items", "comment", &n, words]);
    assert_eq!(
        (&said["comment"]["as"], &said["group"]),
        (&json!("answer"), &json!("planned"))
    );
    let kept = shown(&live, &n);
    assert_eq!(kept["gates"][0]["option"], words);
    assert_eq!(kinds(&kept), ["added", "gate", "decided"]);
    // The bot reads all of it, not its first words.
    let told = mesa(&live, &["reports", &home], &[])["reports"].clone();
    assert_eq!(told[0]["option"], words, "{told}");

    let start = ["worker", "lantern-cove", "--task", &task];
    let worker = id(&mesa(&live, &start, &inside(&home))["worker"]);
    hook(&live, &worker, "UserPromptSubmit");
    mesa(
        &live,
        &["report", "question", "Round up?"],
        &inside(&worker),
    );
    hook(&live, &worker, "Stop");
    let said = done(&live, &["items", "comment", &n, "Yes\nto the centimetre"]);
    assert!(said["comment"]["question"].is_string(), "{said}");
    assert!(once(&live, &format!("typed-{worker}"), "centimetre").contains("centimetre"));
    let kept = shown(&live, &n);
    let all = kept["activity"].as_array().unwrap();
    let answers: Vec<&Value> = all.iter().filter(|e| e["kind"] == "answered").collect();
    assert_eq!(answers.len(), 1, "{kept}");
    assert_eq!(answers[0]["text"], "Yes\nto the centimetre");
}

#[test]
fn items_are_found_by_number_title_and_text_closed_ones_too() {
    let live = with_claude();
    let (pay, tide) = (item(&live, "Pay button"), item(&live, "Tide chart"));
    done(&live, &["items", "comment", &pay, "Only on iOS"]);
    done(
        &live,
        &["items", "close", &tide, "--reason", "The harbour took it"],
    );
    let found = |words: &str| {
        let items = done(&live, &["items", "scout", "--search", words]);
        let of = |group: &str| items[group].as_array().unwrap().clone();
        let all = [of("planned"), of("closed")].concat();
        all.iter()
            .map(|i| i["number"].to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(found("IOS pay"), [pay.as_str()]);
    assert_eq!(found("harbour"), [tide.as_str()]);
    assert_eq!(found(&format!("#{tide}")), [tide.as_str()]);
    assert!(found("pay harbour").is_empty());
}

#[test]
fn an_item_handed_over_keeps_its_history_and_its_worker() {
    let live = with_claude();
    let (home, _) = chat(&live);
    hook(&live, &home, "Stop");
    done(&live, &["create", "reef", "--purpose", "Watch the reef."]);
    let reef = id(&done(&live, &["chat", "reef"])["id"]);
    hook(&live, &reef, "Stop");
    let n = item(&live, "Pay button");
    let url = "https://github.com/acme/web/pull/7";
    done(&live, &["items", "link", &n, url]);
    let task = id(&shown(&live, &n)["id"]);
    let start = ["worker", "lantern-cove", "--task", &task];
    let worker = id(&mesa(&live, &start, &inside(&home))["worker"]);

    // Only the person gives one bot's work to another.
    let hand = [
        "bots",
        "items",
        "hand",
        &n,
        "--to",
        "reef",
        "--note",
        "Mind the iOS case",
    ];
    assert!(
        refused(&live, &hand, &inside(&home))
            .1
            .contains("only the person")
    );
    let handed = mesa(&live, &hand, &[]);
    assert_eq!(handed["handed"]["worker"], worker.as_str());
    assert_eq!(handed["handed"]["told"]["session"], reef.as_str());
    let typed = once(&live, &format!("typed-{reef}"), "iOS case");
    assert!(typed.contains(&format!("Item #{n} is yours now")) && typed.contains(&worker));
    let kept = shown(&live, &n);
    assert_eq!(
        (&kept["bot"], &kept["links"][0]["url"]),
        (&json!("reef"), &json!(url))
    );
    assert_eq!(kinds(&kept)[..2], ["added", "link"]);
    assert_eq!(kept["state"], "running");
    assert!(refused(&live, &hand, &[]).1.contains("already"));

    // Its worker goes on under scout, and reef hears how it ended.
    hook(&live, &reef, "Stop");
    mesa(
        &live,
        &["report", "done", "Fixed the tap"],
        &inside(&worker),
    );
    assert!(once(&live, &format!("typed-{reef}"), "Fixed the tap").contains("Fixed the tap"));
    assert_eq!(shown(&live, &n)["state"], "succeeded");
}

#[test]
fn an_item_handed_to_the_person_is_theirs_until_they_give_it_back() {
    let live = with_claude();
    let (home, _) = chat(&live);
    hook(&live, &home, "Stop");
    let n = item(&live, "Pay button");
    let task = id(&shown(&live, &n)["id"]);
    let give = [
        "bots",
        "items",
        "hand",
        &n,
        "--person",
        "--note",
        "Needs the shop's key",
    ];
    let given = mesa(&live, &give, &inside(&home));
    assert_eq!(
        (&given["group"], &given["assignee"]),
        (&json!("needsYou"), &json!("person"))
    );
    assert_eq!(given["needs"][0]["text"], "Needs the shop's key");
    let start = ["worker", "lantern-cove", "--task", &task];
    assert!(
        refused(&live, &start, &inside(&home))
            .1
            .contains("the person's")
    );
    let back = done(&live, &["items", "hand", &n, "--to", "scout"]);
    assert_eq!(
        (&back["group"], back.get("assignee")),
        (&json!("planned"), None)
    );
    // One they take themselves asks nothing of them.
    assert_eq!(
        done(&live, &["items", "hand", &n, "--person"])["group"],
        "planned"
    );
    let args = ["bots", "items", "hand", &n];
    assert!(refused(&live, &args, &[]).1.contains("--person"));
}
