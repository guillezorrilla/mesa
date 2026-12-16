//! The app cases of a bot's dashboard (ADR-0039): the bot writes a draft, the person keeps it.
#![cfg(debug_assertions)]

mod common;

use common::bots::{done, inside, refused, scout, set};
use common::{Live, case};
use serde_json::{Value, json};

const FILE: &str = "bots/scout/dashboard.md";

fn write(live: &Live, session: &str, text: &str) -> (Option<i32>, String) {
    let args = [
        "vault",
        "save",
        "note",
        "--title",
        "Harbor health",
        "--path",
        FILE,
        "--json",
    ];
    let (status, out, _) = live.run(&args, text, &inside(session));
    (status, out)
}

#[test]
fn bots_dashboard_help() {
    case("bots-dashboard-help", &["bots", "dashboard", "--help"], 0);
}

fn texts(dashboard: &Value) -> [&Value; 2] {
    ["draft", "kept"].map(|version| &dashboard[version]["text"])
}

#[test]
fn what_the_bot_writes_is_a_draft_until_the_person_keeps_it() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("mine0001", json!({}));
    let show = || done(&live, &["dashboard", "scout"]);
    assert_eq!(texts(&show()), [&Value::Null, &Value::Null]);
    let keep = ["bots", "dashboard", "keep", "scout"];
    let discard = ["bots", "dashboard", "discard", "scout"];
    assert_eq!(refused(&live, &keep, &[]).0, "not_found");

    let (status, out) = write(&live, "mine0001", "Mine");
    assert!(
        status != Some(0) && out.contains("only scout's own"),
        "{out}"
    );
    assert_eq!(write(&live, "home0001", "Green days: 8").0, Some(0));
    let first = json!("# Harbor health\n\nGreen days: 8\n");
    assert_eq!(texts(&show()), [&first, &Value::Null]);
    for args in [&keep, &discard] {
        let (_, message) = refused(&live, args, &inside("home0001"));
        assert!(message.contains("is the person's"), "{message}");
    }

    let kept = done(&live, &["dashboard", "keep", "scout"]);
    assert_eq!(texts(&kept), [&Value::Null, &first]);
    assert!(kept["kept"]["at"].is_string() && kept["receipt"]["id"].is_string());

    assert_eq!(write(&live, "home0001", "Green days: 9").0, Some(0));
    let second = json!("# Harbor health\n\nGreen days: 9\n");
    assert_eq!(texts(&show()), [&second, &first]);
    done(&live, &["dashboard", "discard", "scout"]);
    assert_eq!(texts(&show()), [&Value::Null, &first]);

    // The bot writes over what a discard put back, and a rename takes both along.
    assert_eq!(write(&live, "home0001", "Green days: 9").0, Some(0));
    set(&live, &["name", "lookout"]);
    let moved = done(&live, &["dashboard", "lookout"]);
    assert_eq!(texts(&moved), [&second, &first]);
}

#[test]
fn a_first_draft_discarded_leaves_none() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    assert_eq!(write(&live, "home0001", "Green days: 8").0, Some(0));
    let left = done(&live, &["dashboard", "discard", "scout"]);
    assert_eq!(texts(&left), [&Value::Null, &Value::Null]);
    assert!(!live.home.join("vault").join(FILE).exists());
}
