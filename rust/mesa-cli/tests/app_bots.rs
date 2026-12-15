//! The app cases of `mesa bots` (ADR-0039), in the case's home with its vault and fake agents.
#![cfg(debug_assertions)]

mod common;

use common::{Live, case};
use serde_json::{Value, json};

const FILE: &str = ".mesa/default/bots.yaml";
const NOTE: &str = "vault/bots/scout.md";

#[test]
fn bots_create_help() {
    case("bots-create-help", &["bots", "create", "--help"], 0);
}

#[test]
fn bots_set_help() {
    case("bots-set-help", &["bots", "set", "--help"], 0);
}

/// The bot `scout` on lantern-cove, with a purpose.
fn scout(live: &Live) -> Value {
    let purpose = "Watch the tide tables.";
    let args = [
        "bots",
        "create",
        "scout",
        "--project",
        "lantern-cove",
        "--purpose",
        purpose,
        "--json",
    ];
    live.json(&args, &[])["data"].clone()
}

/// `mesa <args> --json` that must fail: its code and message.
fn refused(live: &Live, args: &[&str], env: &[(&str, &str)]) -> (String, String) {
    let args = [args, &["--json"]].concat();
    let (status, out, err) = live.run(&args, "", env);
    assert_ne!(status, Some(0), "mesa {args:?}: {out}");
    let said: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"));
    let text = |key: &str| said["error"][key].as_str().unwrap().to_owned();
    (text("code"), text("message"))
}

#[test]
fn bots_list_is_empty_with_no_file_and_makes_none() {
    let live = Live::new();
    assert_eq!(
        live.json(&["bots", "list", "--json"], &[])["data"],
        json!([])
    );
    assert!(!live.home.join(FILE).exists());
    assert!(!live.home.join("vault/bots").exists());
}

#[test]
fn bots_create_writes_the_record_and_its_note() {
    let live = Live::new();
    let made = scout(&live);
    assert_eq!(made["name"], "scout");
    assert_eq!(made["agent"], "claude");
    assert_eq!(made["note"], "bots/scout.md");
    assert!(made["receipt"]["id"].is_string());
    let note = live.read(NOTE);
    assert!(
        note.ends_with("# scout\n\n## Purpose\n\nWatch the tide tables.\n\n## Memory\n"),
        "{note}"
    );
    assert!(live.read("vault/index.md").contains("[[bots/scout]]"));
    let listed = live.json(&["bots", "list", "--json"], &[]);
    assert_eq!(listed["data"][0]["project"], "lantern-cove");
    let shown = live.json(&["bots", "show", "SCOUT", "--json"], &[]);
    assert_eq!(shown["data"]["purpose"], "Watch the tide tables.");
}

#[test]
fn bots_create_refuses_what_cannot_start() {
    let live = Live::new();
    scout(&live);
    for (args, code) in [
        (&["bots", "create", "Scout"][..], "usage"),
        (&["bots", "create", "tide pool"], "usage"),
        (
            &["bots", "create", "tide", "--project", "nowhere"],
            "not_found",
        ),
        (
            &["bots", "create", "tide", "--agent", "antigravity"],
            "usage",
        ),
        (
            &[
                "bots", "create", "tide", "--agent", "codex", "--model", "sonnet",
            ],
            "usage",
        ),
        (
            &["bots", "create", "tide", "--purpose", "a\n## Memory"],
            "usage",
        ),
        (&["bots", "show", "tide"], "not_found"),
    ] {
        assert_eq!(refused(&live, args, &[]).0, code, "{args:?}");
    }
    assert!(!live.home.join("vault/bots/tide.md").exists());
}

#[test]
fn bots_set_changes_several_fields_all_or_none() {
    let live = Live::new();
    let id = scout(&live)["id"].clone();
    let wrong = ["bots", "set", "scout", "model", "opus", "effort", "huge"];
    assert_eq!(refused(&live, &wrong, &[]).0, "usage");
    assert!(!live.read(FILE).contains("opus"));

    live.session("home0001", json!({"bot": "scout"}));
    let set = [
        "bots",
        "set",
        "scout",
        "name",
        "lookout",
        "purpose",
        "Count boats.",
        "model",
        "opus",
        "--json",
    ];
    let set = live.json(&set, &[])["data"].clone();
    assert_eq!(set["id"], id);
    assert_eq!(set["applies"], "next-session");
    assert_eq!(set["changes"][0], json!({"key": "name", "applies": "now"}));
    assert_eq!(set["purpose"], "Count boats.");
    assert!(!live.home.join(NOTE).exists());
    let note = live.read("vault/bots/lookout.md");
    assert!(
        note.contains("bot: lookout") && note.contains("# lookout\n"),
        "{note}"
    );
    let index = live.read("vault/index.md");
    assert!(
        index.contains("- [[bots/lookout]]: bot lookout\n"),
        "{index}"
    );
    assert!(!index.contains("scout"), "{index}");
    let home: Value =
        serde_json::from_str(&live.read(".mesa/default/sessions/home0001.json")).unwrap();
    assert_eq!(home["bot"], "lookout");

    let cleared = live.json(&["bots", "set", "lookout", "model", "", "--json"], &[]);
    assert!(cleared["data"].get("model").is_none());
    let renamed = live.json(&["bots", "set", "lookout", "name", "scout", "--json"], &[]);
    assert_eq!(renamed["data"]["applies"], "now");
}

#[test]
fn bots_set_refuses_a_name_in_use() {
    let live = Live::new();
    scout(&live);
    live.json(&["bots", "create", "tide", "--json"], &[]);
    let args = ["bots", "set", "tide", "name", "scout", "purpose", "x"];
    assert_eq!(refused(&live, &args, &[]).0, "usage");
    live.write("vault/bots/kept.md", "---\nsource: mesa\n---\n# kept\n");
    let args = ["bots", "set", "tide", "name", "kept"];
    assert_eq!(refused(&live, &args, &[]).0, "usage");
    let shown = live.json(&["bots", "show", "tide", "--json"], &[]);
    assert_eq!(shown["data"]["purpose"], "");
}

#[test]
fn bots_remove_keeps_the_note_and_waits_for_its_sessions() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    let (code, message) = refused(&live, &["bots", "remove", "scout"], &[]);
    assert_eq!(code, "usage");
    assert!(
        message.contains("home0001") && message.contains("work0001"),
        "{message}"
    );
    let removed = live.json(&["bots", "remove", "scout", "--stop", "--json"], &[])["data"].clone();
    assert_eq!(removed["stopped"].as_array().unwrap().len(), 2);
    assert_eq!(removed["note"], "bots/scout.md");
    assert!(live.home.join(NOTE).exists());
    assert_eq!(
        live.json(&["bots", "list", "--json"], &[])["data"],
        json!([])
    );
    // Made again, it has its memory back.
    let again = live.json(&["bots", "create", "scout", "--json"], &[]);
    assert_eq!(again["data"]["purpose"], "Watch the tide tables.");
}

#[test]
fn bots_are_changed_by_no_bot() {
    let live = Live::new();
    scout(&live);
    live.session("home0001", json!({"bot": "scout"}));
    live.session("work0001", json!({"parent": "home0001"}));
    let inside = [("MESA_SESSION_ID", "work0001"), ("MESA_PROFILE", "default")];
    for args in [
        &["bots", "create", "tide"][..],
        &["bots", "set", "scout", "model", "opus"],
        &["bots", "remove", "scout", "--stop"],
    ] {
        let (code, message) = refused(&live, args, &inside);
        assert_eq!(code, "usage", "{args:?}");
        assert!(message.contains("a bot"), "{message}");
    }
}
