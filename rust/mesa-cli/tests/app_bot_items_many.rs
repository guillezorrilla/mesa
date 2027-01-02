//! The app cases of a long list of a bot's items (ADR-0039): several changed at once, one put aside
//! until it asks something, one nothing happened to for days, and a file in a comment.

use crate::common;

use std::os::unix::fs::PermissionsExt;

use common::bots::{chat, done, hook, inside, mesa, once, refused, scout, set, with_claude};
use common::{Live, ago};
use serde_json::{Value, json};

/// Items #1 to #`count`, one more where `asked` by its gate.
fn listed(count: usize) -> Live {
    let live = Live::new();
    scout(&live);
    for n in 1..=count {
        let title = format!("Tide {n}");
        done(
            &live,
            &["items", "add", "scout", &title, "--done", "It is so"],
        );
    }
    live
}

fn gate(live: &Live, n: &str) -> String {
    let task = done(live, &["items", "show", n])["id"].clone();
    let task = task.as_str().unwrap();
    let asks = [
        "gates",
        "create",
        "Metres?",
        "--options",
        "yes,no",
        "--task",
        task,
    ];
    mesa(live, &asks, &[])["id"].as_str().unwrap().to_owned()
}

/// What became of each item when one of them failed.
fn partly(live: &Live, args: &[&str]) -> Value {
    let (status, out, err) = live.run(&[&["bots", "items"], args, &["--json"]].concat(), "", &[]);
    assert_eq!(status, Some(2), "{out}{err}");
    serde_json::from_str::<Value>(&out).unwrap()["data"]["items"].clone()
}

fn group(live: &Live, n: &str) -> String {
    let row = done(live, &["items", "show", n]);
    row["group"].as_str().unwrap().to_owned()
}

#[test]
fn several_items_are_closed_moved_and_snoozed_at_once() {
    let live = listed(5);
    gate(&live, "2");
    let said = partly(&live, &["close", "1", "2", "3", "99"]);
    let ok: Vec<&Value> = (0..4).map(|n| &said[n]["ok"]).collect();
    assert_eq!(ok, [true, false, true, false], "{said}");
    assert_eq!(said[0]["result"]["group"], "closed");
    let why = said[1]["error"]["message"].as_str().unwrap();
    assert!(why.contains("#2 waits on your answer: Metres?"), "{why}");
    assert_eq!(said[3]["error"]["code"], "not_found");
    // Nor alone, until it is said.
    assert_eq!(
        refused(&live, &["bots", "items", "close", "2"], &[]).0,
        "usage"
    );
    let ends = ["bots", "items", "set", "2", "state", "succeeded"];
    assert_eq!(refused(&live, &ends, &[]).0, "usage");
    let shut = done(&live, &["items", "close", "2", "--unanswered"]);
    assert_eq!(shut["group"], "closed");

    let moved = done(&live, &["items", "move", "finding", "4", "#5"]);
    assert_eq!(moved["items"][1]["result"]["group"], "findings");
    let one = done(&live, &["items", "move", "running", "4"]);
    assert_eq!(one["group"], "inProgress");
    assert_eq!(
        done(&live, &["items", "move", "planned", "4"])["group"],
        "planned"
    );
    let said = partly(&live, &["move", "planned", "5", "1"]);
    assert_eq!(
        (&said[0]["ok"], &said[1]["ok"]),
        (&json!(true), &json!(false))
    );
    for wrong in [["move", "succeeded", "4"], ["move", "needsYou", "4"]] {
        let args = [&["bots", "items"], &wrong[..]].concat();
        assert_eq!(refused(&live, &args, &[]).0, "usage");
    }
    let said = partly(&live, &["snooze", "4", "5", "1", "--days", "3"]);
    assert!(said[0]["result"]["snoozedUntil"].is_string(), "{said}");
    assert_eq!(
        (&said[1]["ok"], &said[2]["ok"]),
        (&json!(true), &json!(false))
    );
}

#[test]
fn any_open_item_is_snoozed_until_its_bot_asks() {
    let live = listed(1);
    let needs = || done(&live, &["needs"])["needs"].as_array().unwrap().len();
    let count = || done(&live, &["list"])[0]["needsYou"]["count"].clone();
    let snooze = || done(&live, &["items", "snooze", "1", "--days", "7"]);
    let first = gate(&live, "1");
    assert_eq!((group(&live, "1").as_str(), needs()), ("needsYou", 1));
    assert_eq!(count(), 1);
    // Put aside with its question open, it waits on nobody meanwhile.
    let aside = snooze();
    assert!(
        aside["snoozedUntil"].is_string() && aside["group"] == "planned",
        "{aside}"
    );
    assert_eq!((needs(), count()), (0, json!(0)));
    // A later question brings it back, and for good.
    gate(&live, "1");
    assert_eq!((group(&live, "1").as_str(), needs()), ("needsYou", 1));
    mesa(&live, &["gates", "resolve", &first, "yes"], &[]);
    let back = done(&live, &["items", "show", "1"]);
    assert!(back.get("snoozedUntil").is_none(), "{back}");
    // And so does its end by itself.
    let until = snooze()["snoozedUntil"].as_str().unwrap().to_owned();
    let file = ".mesa/default/tasks.json";
    live.write(file, &live.read(file).replace(&until, &ago(1)));
    assert_eq!(group(&live, "1"), "needsYou");
}

#[test]
fn an_item_is_marked_stale_only_when_its_bot_says_after_how_long() {
    let live = listed(2);
    let file = ".mesa/default/tasks.json";
    let mut tasks: Value = serde_json::from_str(&live.read(file)).unwrap();
    let all = tasks["tasks"].as_array_mut().unwrap().iter_mut();
    for task in all.filter(|t| t.get("number").is_some()) {
        task["createdAt"] = json!(ago(24 * 9));
        for entry in task["activity"].as_array_mut().unwrap() {
            entry["at"] = json!(ago(24 * 9));
        }
    }
    live.write(file, &tasks.to_string());
    let stale = |n: &str| done(&live, &["items", "show", n]).get("stale").cloned();
    assert_eq!(stale("1"), None, "off until turned on");
    assert_eq!(set(&live, &["staleDays", "7"])["staleDays"], 7);
    assert_eq!(stale("1"), Some(json!(9)));
    let (_, said, _) = live.run(&["bots", "items", "scout"], "", &[]);
    assert!(said.contains("(stale: no change for 9 days)"), "{said}");
    done(&live, &["items", "set", "1", "title", "High tide"]);
    assert_eq!(stale("1"), None);
    assert_eq!(stale("2"), Some(json!(9)));
    done(&live, &["items", "move", "finding", "2"]);
    assert_eq!(stale("2"), None, "a move is a change");
    done(&live, &["items", "snooze", "2", "--days", "1"]);
    assert_eq!(stale("2"), None);
    done(&live, &["items", "snooze", "2", "--off"]);
    assert_eq!(stale("2"), None);
    for wrong in ["-1", "366", "soon"] {
        let args = ["bots", "set", "scout", "staleDays", wrong];
        assert_eq!(refused(&live, &args, &[]).0, "usage");
    }
    assert_eq!(set(&live, &["staleDays", "0"])["staleDays"], 0);
}

#[test]
fn a_comment_takes_files_its_bot_can_read() {
    let live = with_claude();
    let (home, _) = chat(&live);
    hook(&live, &home, "Stop");
    let item = ["items", "add", "scout", "Pay button", "--done", "It is so"];
    let id = done(&live, &item)["id"].as_str().unwrap().to_owned();
    live.write("notes/tide table.txt", "High water 04:10");
    let path = live.home.join("notes/tide table.txt");
    let path = path.to_str().unwrap();
    let comment = |text: &str, file: &str| {
        let args = ["items", "comment", "1", text, "--file", file];
        done(&live, &args)["comment"]["as"].clone()
    };
    assert_eq!(comment("Use this", path), "message");
    let last = || {
        let shown = done(&live, &["items", "show", "1"]);
        shown["activity"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .clone()
    };
    let kept = last();
    assert_eq!(
        (&kept["text"], &kept["files"][0]["name"]),
        (&json!("Use this"), &json!("tide table.txt"))
    );
    let copy = kept["files"][0]["path"].as_str().unwrap().to_owned();
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "High water 04:10");
    assert_eq!(
        std::fs::metadata(&copy).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(
        copy.contains(&format!("/sessions/journals/{id}-")),
        "{copy}"
    );
    let typed = once(&live, &format!("typed-{home}"), "Read this file");
    assert!(typed.contains(&copy), "{typed}");

    // The copy a paste in the app made is that one, and a file may say it all.
    hook(&live, &home, "Stop");
    comment("", &copy);
    let kept = last();
    assert!(kept.get("text").is_none() && kept["files"][0]["path"] == copy.as_str());
    assert_eq!(kept["files"][0]["name"], "tide table.txt");

    // What is pasted is kept the same way, before it is sent.
    let pasted = json!({"name": "tide table.txt", "data": "SGlnaCB3YXRlciAwNDoxMA=="});
    let args = ["bots", "items", "attach", "1", "--json"];
    let kept = live.said(&args, &pasted.to_string(), &[]);
    assert_eq!(kept["data"]["path"], copy.as_str(), "{kept}");

    // A session's own is kept with its file too.
    let note = ["bots", "items", "comment", "1", "Read it", "--file", path];
    assert_eq!(mesa(&live, &note, &inside(&home))["comment"]["as"], "note");
    assert_eq!(last()["files"][0]["path"], copy.as_str());

    // One that answers a gate is kept on the item, and a refused paste leaves what was sent.
    gate(&live, "1");
    assert_eq!(comment(&"m".repeat(2_100), path), "answer");
    assert_eq!(last()["files"][0]["path"], copy.as_str());
    // With --answers the files go with the one it names, and nowhere once that is settled.
    let named = gate(&live, "1");
    let run = |answers: &str| {
        let args = ["bots", "items", "comment", "1", "In feet", "--file", path];
        let args = [&args[..], &["--answers", answers, "--json"]].concat();
        serde_json::from_str::<Value>(&live.run(&args, "", &[]).1).unwrap()
    };
    let count = || {
        let shown = done(&live, &["items", "show", "1"]);
        shown["activity"].as_array().unwrap().len()
    };
    let before = count();
    assert_eq!(run("none")["error"]["details"]["stale"], true);
    assert_eq!(count(), before);
    let said = run(&named);
    assert_eq!(said["data"]["comment"]["gate"], named.as_str(), "{said}");
    assert_eq!(last()["files"][0]["path"], copy.as_str());
    let before = count();
    assert_eq!(run(&named)["error"]["details"]["stale"], true);
    assert_eq!(count(), before);
    hook(&live, &home, "Stop");
    let said = run("none");
    assert_eq!(said["data"]["comment"]["as"], "message", "{said}");
    assert_eq!(
        (&last()["text"], &last()["files"][0]["path"]),
        (&json!("In feet"), &json!(copy))
    );

    let reports = live.read(".mesa/default/reports.json");
    assert!(
        reports.contains("Read this file: ") && reports.contains("mmm"),
        "{reports}"
    );
    let pasted =
        json!({"name": "tide table.txt", "data": "SGlnaCB3YXRlciAwNDoxMA==", "image": true});
    let (status, ..) = live.run(&args, &pasted.to_string(), &[]);
    assert_eq!(status, Some(2));
    assert!(std::path::Path::new(&copy).exists());

    live.write("notes/big.bin", &"x".repeat(5 * 1024 * 1024 + 1));
    let big = live.home.join("notes/big.bin");
    let folder = live.home.join("notes");
    for wrong in [
        big.to_str().unwrap(),
        folder.to_str().unwrap(),
        "/no/such/file",
    ] {
        let args = ["bots", "items", "comment", "1", "And this", "--file", wrong];
        assert_eq!(refused(&live, &args, &[]).0, "usage", "{wrong}");
    }
    assert_eq!(last()["files"][0]["path"], copy.as_str());
}
