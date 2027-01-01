//! The app cases of what a bot waits for once: a time or a pull request, told to the chat that made
//! the wait, with its limits.

use crate::common;

use common::Live;
use common::bots::{
    SONNET, chat, done, hook, inside, mesa, once, refused, row, runs, scheduled, set, started,
    tick, used, with_claude,
};
use serde_json::{Value, json};

const PR: &str = "https://github.com/acme/lantern-cove/pull/7";
const BITBUCKET: &str = "https://bitbucket.org/ws/lantern-cove/pull-requests/4";
const BOTS: &str = ".mesa/default/bots.yaml";

/// A scheduled home with scout's Home open and idle, and the forges' fakes: its id.
fn ready() -> (Live, String) {
    let live = with_claude();
    scheduled(&live);
    // What its reviews say on the code is a read of its own.
    live.tool(
        "gh",
        "case \"$1\" in api) cat \"$HOME/gh-code.json\" ;; *) cat \"$HOME/gh-pr.json\" ;; esac",
    );
    live.tool("twg", "cat \"$HOME/twg-pr.json\"");
    let (home, _) = chat(&live);
    started(&live, &home);
    hook(&live, &home, "Stop");
    (live, home)
}

/// Pull request 7 with `over` put over one that is open, its check running and nothing said.
fn github(live: &Live, over: Value) {
    let mut pr = json!({"number": 7, "url": PR, "state": "OPEN", "isCrossRepository": false,
        "headRefName": "fix-tide", "headRefOid": "abc", "updatedAt": "2026-01-02T09:00:00Z",
        "statusCheckRollup": [check(None)], "reviews": [], "comments": []});
    for (key, value) in over.as_object().unwrap() {
        pr[key] = value.clone();
    }
    live.write("gh-pr.json", &pr.to_string());
}

fn check(outcome: Option<&str>) -> Value {
    json!({"__typename": "CheckRun", "name": "ci", "conclusion": outcome,
        "completedAt": outcome.map(|_| "2026-01-02T09:00:00Z")})
}

fn add(live: &Live, by: &str, note: &str, more: &[&str]) -> Value {
    let args = [&["bots", "waits", "add", "scout", note], more].concat();
    match by {
        "" => mesa(live, &args, &[]),
        by => mesa(live, &args, &inside(by)),
    }
}

fn waits(live: &Live) -> Value {
    done(live, &["waits", "scout"])["waits"].clone()
}

/// Every time a wait has on the record, past.
fn all_past(live: &Live, key: &str) {
    let bots: Vec<String> = live
        .read(BOTS)
        .lines()
        .map(|line| match line.split_once(&format!("{key}: ")) {
            Some((indent, _)) if indent.trim().is_empty() => {
                format!("{indent}{key}: 2026-01-02T09:00:00.000Z")
            }
            _ => line.to_owned(),
        })
        .collect();
    live.write(BOTS, &format!("{}\n", bots.join("\n")));
}

#[test]
fn checks_that_finish_wake_the_chat_that_waits_once() {
    let (live, home) = ready();
    github(&live, json!({}));
    let item = mesa(
        &live,
        &[
            "bots",
            "items",
            "add",
            "scout",
            "Fix the tide chart",
            "--done",
            "It is right",
        ],
        &inside(&home),
    );
    let on = [
        "--pr",
        PR,
        "--for",
        "checks",
        "--item",
        item["id"].as_str().unwrap(),
    ];
    let wait = add(&live, &home, "Ask for a review", &on);
    assert_eq!(wait["reason"], "Waiting for the checks of pull request #7");
    let planned = done(&live, &["items", "scout"])["planned"][0].clone();
    assert_eq!(planned["waiting"]["reason"], wait["reason"], "{planned}");
    assert_eq!(
        done(&live, &["show", "scout"])["waits"][0]["id"],
        wait["id"]
    );
    let again = [
        "bots", "waits", "add", "scout", "Again", "--pr", PR, "--for", "checks",
    ];
    assert!(refused(&live, &again, &inside(&home)).1.contains("already"));

    assert_eq!(tick(&live), json!([]));
    github(
        &live,
        json!({"statusCheckRollup": [check(Some("FAILURE"))]}),
    );
    let ran = tick(&live);
    assert_eq!(
        (&ran[0]["status"], &ran[0]["result"]["session"]),
        (&json!("done"), &json!(home)),
        "{ran}"
    );
    let typed = once(&live, &format!("typed-{home}"), "Ask for a review");
    assert!(typed.contains("these did not pass: ci"), "{typed}");
    // Over: it is on no list, and never comes again.
    assert_eq!(waits(&live), json!([]));
    hook(&live, &home, "Stop");
    tick(&live);
    assert!(!live.read(BOTS).contains("waits:"));
    assert_eq!(runs(&live).as_array().unwrap().len(), 1);
    assert!(
        done(&live, &["items", "scout"])["planned"][0]
            .get("waiting")
            .is_none()
    );
    // What is so already is said at once.
    let late = [
        "bots", "waits", "add", "scout", "Late", "--pr", PR, "--for", "checks",
    ];
    assert!(refused(&live, &late, &[]).1.contains("nothing to wait for"));
}

#[test]
fn a_bitbucket_comment_wakes_the_bot_and_a_bots_own_does_not() {
    let (live, home) = ready();
    let pr = |comments: Value| {
        let pr = json!({"id": 4, "state": "OPEN", "links": {"html": {"href": BITBUCKET}}, "updated_on": "2026-01-02T09:00:00+00:00",
            "source": {"branch": {"name": "fix-tide"}}, "participants": [], "_statuses": [], "_comments": comments});
        live.write("twg-pr.json", &pr.to_string());
    };
    let said = |id: u64, text: &str| {
        json!({"id": id, "created_on": format!("2026-01-02T09:0{id}:00.5+00:00"),
        "user": {"display_name": "Pebble", "account_id": "a1"}, "content": {"raw": text}})
    };
    let (old, own) = (said(1, "Old"), said(2, "Done.\n\n(from a Mesa bot)"));
    pr(json!([old]));
    add(
        &live,
        &home,
        "Answer it",
        &["--pr", BITBUCKET, "--for", "comment"],
    );
    pr(json!([old, own]));
    assert_eq!(tick(&live), json!([]));
    pr(json!([old, own, said(3, "Why metres?")]));
    assert_eq!(tick(&live)[0]["status"], "done");
    let typed = once(&live, &format!("typed-{home}"), "Answer it");
    assert!(
        typed.contains("pull request #4 got a comment") && typed.contains("Pebble"),
        "{typed}"
    );
    // An author Mesa cannot trust is named, and their words stay there.
    assert!(!typed.contains("Why metres?"), "{typed}");
}

#[test]
fn a_time_waits_for_a_paused_bot_and_for_its_budget() {
    let (live, home) = ready();
    add(
        &live,
        "",
        "Post the tide report",
        &["--at", "2999-01-04 09:00"],
    );
    assert_eq!(tick(&live), json!([]));
    done(&live, &["pause", "scout"]);
    all_past(&live, "at");
    assert_eq!(tick(&live)[0]["status"], "queued");
    let held = waits(&live);
    assert!(
        held[0]["held"].as_str().unwrap().contains("paused"),
        "{held}"
    );
    done(&live, &["resume", "scout"]);
    hook(&live, &home, "Stop");
    let now = "2026-12-31T09:00:00.000Z";
    used(&live, &[row(&home, now, SONNET)]);
    let budget = set(&live, &["budgetUsdPerWeek", "0.5"]);
    assert_eq!(budget["budgetUsdPerWeek"], 0.5);
    let ran = tick(&live);
    assert_eq!(ran[0]["status"], "queued", "{ran}");
    let why = ran[0]["reason"].as_str().unwrap();
    assert!(why.contains("has spent its budget"), "{ran}");
    set(&live, &["budgetUsdPerWeek", "0"]);
    tick(&live);
    let typed = once(&live, &format!("typed-{home}"), "tide report");
    assert!(
        typed.contains("A wait the person made for you is over"),
        "{typed}"
    );
}

#[test]
fn a_wait_comes_back_to_the_session_that_made_it() {
    let (live, home) = ready();
    let args = ["worker", "lantern-cove", "count the boats"];
    let made = mesa(&live, &args, &inside(&home));
    let worker = made["worker"].as_str().unwrap().to_owned();
    hook(&live, &worker, "Stop");
    add(&live, &worker, "Count again", &["--at", "2999-01-04 09:00"]);
    all_past(&live, "at");
    let ran = tick(&live);
    assert_eq!(ran[0]["result"]["session"], worker.as_str(), "{ran}");
    once(&live, &format!("typed-{worker}"), "Count again");

    // A separate chat hears of its own too, and once the person closed it the Home does.
    let begun = done(&live, &["chats", "start", "scout", "Read the log"]);
    let chat = begun["session"].as_str().unwrap();
    hook(&live, chat, "Stop");
    for (note, hears) in [("Read it again", chat), ("Read it at last", &home)] {
        add(&live, chat, note, &["--at", "2999-01-04 09:00"]);
        if hears != chat {
            mesa(&live, &["bots", "chats", "close", chat], &[]);
        }
        all_past(&live, "at");
        let ran = tick(&live);
        assert_eq!(ran[0]["result"]["session"], *hears, "{ran}");
        once(&live, &format!("typed-{hears}"), note);
        hook(&live, hears, "Stop");
    }
}

#[test]
fn a_wait_expires_and_a_cancelled_one_stays_in_the_history() {
    let (live, home) = ready();
    github(&live, json!({}));
    add(
        &live,
        &home,
        "Look again",
        &["--pr", PR, "--for", "review", "--days", "2"],
    );
    all_past(&live, "expiresAt");
    assert_eq!(tick(&live)[0]["trigger"]["value"], "expired");
    let typed = once(&live, &format!("typed-{home}"), "Look again");
    assert!(
        typed.contains("it expired with no review on pull request #7"),
        "{typed}"
    );
    let wait = add(&live, &home, "Merged?", &["--pr", PR, "--for", "closed"]);
    let id = wait["id"].as_str().unwrap();
    done(&live, &["waits", "cancel", "scout", id]);
    let last = runs(&live)[1].clone();
    assert_eq!(
        (&last["status"], &last["reason"]),
        (&json!("cancelled"), &json!("by the person"))
    );
    assert_eq!(waits(&live), json!([]));
    assert_eq!(
        refused(&live, &["bots", "waits", "cancel", "scout", id], &[]).0,
        "not_found"
    );
}

/// A comment of a person, written now. The second passes, so that it is not in the next one's too.
fn said(n: usize) -> Value {
    let at = common::now();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    json!({"id": format!("c{n}"), "author": {"login": "pebble"}, "authorAssociation": "MEMBER",
        "body": format!("Word {n}"), "createdAt": at})
}

#[test]
fn a_bot_hears_what_was_said_while_it_answered_and_not_its_own_reply_on_the_code() {
    let (live, home) = ready();
    github(&live, json!({}));
    let on = ["--pr", PR, "--for", "comment"];
    add(&live, &home, "Answer it", &on);
    let review = json!({"id": "r1", "author": {"login": "pebble"}, "authorAssociation": "MEMBER",
        "state": "COMMENTED", "body": "", "submittedAt": common::now()});
    let code = |words: &str| {
        let node = json!({"id": "r1", "comments": {"nodes": [{"body": words}]}});
        let read = json!({"data": {"repository": {"pullRequest": {"reviews": {"nodes": [node]}}}}});
        live.write("gh-code.json", &read.to_string());
    };
    code("Done.\n\n(from a Mesa bot)");
    github(&live, json!({"reviews": [review]}));
    assert_eq!(tick(&live), json!([]));
    let first = said(1);
    github(&live, json!({"reviews": [review], "comments": [first]}));
    assert_eq!(tick(&live)[0]["status"], "done");
    once(&live, &format!("typed-{home}"), "Word 1");
    // It comes before the bot waits again.
    github(
        &live,
        json!({"reviews": [review], "comments": [first, said(2)]}),
    );
    hook(&live, &home, "Stop");
    add(&live, &home, "Answer it", &on);
    assert_eq!(tick(&live)[0]["status"], "done");
    once(&live, &format!("typed-{home}"), "Word 2");
}

#[test]
fn a_bot_stops_waiting_by_itself_until_the_person_writes() {
    let (live, home) = ready();
    let mut comments = Vec::new();
    github(&live, json!({}));
    for n in 1..=4 {
        add(&live, &home, "Answer it", &["--pr", PR, "--for", "comment"]);
        comments.push(said(n));
        github(&live, json!({"comments": comments}));
        assert_eq!(tick(&live)[0]["status"], "done", "{n}");
        once(&live, &format!("typed-{home}"), &format!("Word {n}"));
        hook(&live, &home, "Stop");
    }
    let fifth = [
        "bots",
        "waits",
        "add",
        "scout",
        "Answer it",
        "--pr",
        PR,
        "--for",
        "comment",
    ];
    let why = refused(&live, &fifth, &inside(&home)).1;
    assert!(why.contains("no word from the person"), "{why}");
    let wrote = |text: &str| {
        let conversation = common::bots::record(&live, &home)["agentSessionId"].clone();
        let said = json!({"hook_event_name": "UserPromptSubmit", "session_id": conversation, "prompt": text});
        live.run(&["hook", "claude"], &said.to_string(), &inside(&home));
    };
    wrote("[mesa] A wait you made is over");
    refused(&live, &fifth, &inside(&home));
    wrote("Go on");
    add(&live, &home, "Answer it", &["--pr", PR, "--for", "comment"]);
}

#[test]
fn a_wait_is_the_bots_own_or_the_persons_and_says_what_is_wrong() {
    let (live, home) = ready();
    github(&live, json!({}));
    done(&live, &["create", "wren"]);
    let other = [
        "bots",
        "waits",
        "add",
        "wren",
        "x",
        "--at",
        "2999-01-04 09:00",
    ];
    assert_eq!(refused(&live, &other, &inside(&home)).0, "usage");
    for (more, why) in [
        (&["--at", "2026-01-02 09:00"][..], "is past"),
        (&["--at", "Friday at 9"], "local time"),
        (&["--pr", PR], "--for is"),
        (
            &["--pr", "https://example.com/7", "--for", "checks"],
            "GitHub or Bitbucket",
        ),
        (
            &["--pr", PR, "--for", "checks", "--days", "90"],
            "from 1 to 30",
        ),
        (&[], "what to wait for"),
    ] {
        let args = [&["bots", "waits", "add", "scout", "x"], more].concat();
        let said = refused(&live, &args, &[]).1;
        assert!(said.contains(why), "{said}");
    }
    let rule = "{name: w, when: once, run: ask, bot: scout, prompt: x}";
    let said = refused(&live, &["automations", "add", rule], &[]).1;
    assert!(said.contains("mesa bots waits add"), "{said}");
    for n in 0..10 {
        add(
            &live,
            "",
            &format!("Note {n}"),
            &["--at", "2999-01-04 09:00"],
        );
    }
    let full = [
        "bots",
        "waits",
        "add",
        "scout",
        "x",
        "--at",
        "2999-01-04 09:00",
    ];
    assert!(refused(&live, &full, &[]).1.contains("10 open waits"));
}
