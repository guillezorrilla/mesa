//! What the phone does with a bot: a chat started, an item answered and commented on, a pause, and
//! each of them refused (ADR-0039).

use serde_json::{Value, json};

use crate::common::Live;
use crate::common::bots::{chat, done, hook, inside, mesa, once, with_claude};
use crate::common::phone::Phone;

/// A key as the phone makes one for each send.
pub(super) fn key(name: &str) -> String {
    format!("{name:-<16}")
}

pub(super) fn bot(phone: &mut Phone) -> Value {
    let said = phone.call(json!({"method": "bots"}));
    assert_eq!(said["acts"], true);
    said["bots"][0].clone()
}

/// The result of a call that must work.
pub(super) fn result(reply: Value) -> Value {
    assert!(reply["error"].is_null(), "{reply}");
    reply["result"].clone()
}

pub(super) fn error(reply: Value) -> String {
    let error = reply["error"].as_str();
    error.unwrap_or_else(|| panic!("{reply}")).to_owned()
}

/// How often `text` was typed into session `id`.
fn times(live: &Live, id: &str, text: &str) -> usize {
    once(live, &format!("typed-{id}"), text)
        .matches(text)
        .count()
}

#[test]
fn a_bots_chats_start_on_the_phone_once_and_wait_while_it_is_paused() {
    let live = with_claude();
    let mut phone = Phone::connect(&live);
    let scout = bot(&mut phone);
    assert_eq!(
        (&scout["home"], &scout["paused"]),
        (&Value::Null, &json!(false))
    );
    let start = |text: &str, separate: bool, of: &str| {
        json!({"method": "bot-start", "bot": scout["id"], "text": text, "separate": separate,
            "key": key(of)})
    };

    // The first chat is its Home. The same send asked again gets the first one's answer.
    let first = start("Count the boats", false, "first");
    let home = result(phone.slow(first.clone()));
    assert_eq!(home["status"], "started", "{home}");
    assert_eq!(result(phone.slow(first)), home);
    let id = home["session"].as_str().unwrap().to_owned();
    assert_eq!(bot(&mut phone)["home"], id.as_str());
    assert_eq!(times(&live, &id, "Count the boats"), 1);

    let log = result(phone.slow(start("Read the log", true, "log")));
    let chats = phone.call(json!({"method": "bot-chats", "bot": scout["id"]}))["chats"].clone();
    assert_eq!(chats.as_array().unwrap().len(), 1, "{chats}");
    assert_eq!(
        (&chats[0]["id"], &chats[0]["title"], &chats[0]["standing"]),
        (&log["session"], &json!("Read the log"), &json!("open"))
    );

    // The guardrail's block goes back with its reason and leaves no chat.
    let blocked = result(phone.slow(start("run rm -rf / now", true, "block")));
    assert_eq!(blocked["status"], "blocked", "{blocked}");
    assert!(blocked["reason"].is_string());

    let pause = |paused: bool| json!({"method": "bot-pause", "bot": scout["id"], "paused": paused});
    assert_eq!(result(phone.slow(pause(true))), json!({"paused": true}));
    assert_eq!(bot(&mut phone)["paused"], true);
    assert!(error(phone.slow(start("More", true, "more"))).contains("is paused"));
    assert_eq!(result(phone.slow(pause(false))), json!({"paused": false}));
    assert_eq!(bot(&mut phone)["paused"], false);
}

#[test]
fn an_item_is_read_answered_and_commented_on_from_the_phone() {
    let live = with_claude();
    let (home, _) = chat(&live);
    hook(&live, &home, "Stop");
    let added = done(
        &live,
        &["items", "add", "scout", "Pay button", "--done", "It pays"],
    );
    let (task, n) = (added["id"].as_str().unwrap(), added["number"].to_string());
    let ask = [
        "gates",
        "create",
        "--task",
        task,
        "Which unit?",
        "--options",
        "metres,feet",
    ];
    let gate = mesa(&live, &ask, &inside(&home))["id"].clone();
    let mut phone = Phone::connect(&live);

    let waiting = bot(&mut phone)["needs"][0].clone();
    assert_eq!(
        (&waiting["id"], &waiting["number"]),
        (&json!(task), &added["number"])
    );
    let gates = phone.call(json!({"method": "gates"}))["gates"].clone();
    // The fixture's own gate is on no item.
    assert!(gates[0].get("item").is_none(), "{gates}");
    assert_eq!(gates[1]["item"], task, "{gates}");
    let item = |phone: &mut Phone| phone.call(json!({"method": "bot-item", "id": task}));
    let shown = item(&mut phone);
    assert_eq!(
        (&shown["title"], &shown["doneMeans"]),
        (&json!("Pay button"), &json!("It pays"))
    );
    let options =
        json!({"kind": "gate", "id": gate, "text": "Which unit?", "options": ["metres", "feet"]});
    assert_eq!(shown["needs"], json!([options]));

    let answer = |text: &str, of: &str| json!({"method": "bot-answer", "id": task, "need": gate, "text": text, "key": key(of)});
    let said = result(phone.slow(answer("metres", "a")));
    assert_eq!(said["status"], "answered", "{said}");
    assert_eq!(result(phone.slow(answer("metres", "a"))), said);
    // Settled, a second answer is not a comment either.
    assert_eq!(result(phone.slow(answer("feet", "b")))["status"], "stale");
    let shown = item(&mut phone);
    let last = shown["activity"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(
        (&last["kind"], &last["option"]),
        (&json!("decided"), &json!("metres"))
    );

    let comment = |text: &str, of: &str| json!({"method": "bot-comment", "id": task, "text": text, "key": key(of)});
    // A question that came after the phone read the item is not settled by a comment.
    let again = mesa(&live, &ask, &inside(&home))["id"].clone();
    let late = result(phone.slow(comment("Short labels", "late")));
    assert_eq!(late["status"], "stale");
    assert_eq!(item(&mut phone)["needs"][0]["id"], again);
    mesa(
        &live,
        &["gates", "resolve", again.as_str().unwrap(), "feet"],
        &[],
    );
    for _ in 0..2 {
        let said = result(phone.slow(comment("Use the red one", "c")));
        assert_eq!(
            (&said["status"], &said["session"]),
            (&json!("sent"), &json!(home))
        );
    }
    assert_eq!(times(&live, &home, "Use the red one"), 1);
    done(&live, &["pause", "scout"]);
    assert_eq!(
        result(phone.slow(comment("And the blue", "d")))["status"],
        "held"
    );

    done(&live, &["items", "close", &n]);
    assert!(error(phone.slow(comment("More", "e"))).contains("is closed"));
    assert!(
        error(phone.response(json!({"method": "bot-item", "id": "t-none"}))).contains("no item")
    );
}

#[test]
fn what_the_phone_may_not_do_with_a_bot_is_refused_or_never_answered() {
    let live = with_claude();
    let item = done(
        &live,
        &["items", "add", "scout", "Pay button", "--done", "It pays"],
    )["id"]
        .clone();
    let mut phone = Phone::connect(&live);
    let id = bot(&mut phone)["id"].clone();
    let acts = [
        json!({"method": "bot-start", "bot": id, "text": "Hi", "separate": false, "key": key("a")}),
        json!({"method": "bot-start", "bot": id, "text": "Hi", "separate": true, "key": key("b")}),
        json!({"method": "bot-comment", "id": item, "text": "Hi", "key": key("c")}),
        json!({"method": "bot-answer", "id": item, "need": "g-1", "text": "Hi", "key": key("d")}),
        json!({"method": "bot-pause", "bot": id, "paused": false}),
    ];

    // A call that is not on the list, or is not the paired phone's, gets no answer and does nothing.
    for name in ["bot-remove", "bot-set", "bot-create"] {
        phone.ask("phoneToMacKey", json!({"method": name, "bot": id}));
    }
    for act in &acts {
        phone.ask("macToPhoneKey", act.clone());
    }
    // The next answer is this call's own.
    assert!(bot(&mut phone)["home"].is_null());

    let none = json!({"method": "bot-start", "bot": "b-none", "text": "Hi", "separate": true, "key": key("e")});
    assert!(error(phone.slow(none)).contains("no longer on the Mac"));
    let chats = json!({"method": "bot-chats", "bot": "b-none"});
    assert!(error(phone.response(chats)).contains("no longer on the Mac"));

    // What a managed profile turns off is off here too.
    live.managed(json!({"bots": {"enabled": false}}));
    for act in acts {
        let why = error(phone.slow(act.clone()));
        assert!(why.contains("turned off"), "{act}: {why}");
    }
    assert!(bot(&mut phone)["home"].is_null());
}
