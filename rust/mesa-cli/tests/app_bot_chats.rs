//! The app cases of separate chats with a bot, beside its Home (ADR-0039).

use crate::common;

use common::bots::{
    brief, chat, close, done, hook, inside, mesa, once, record, refused, row, started, used,
    with_claude,
};
use common::{Live, case};
use serde_json::{Value, json};

#[test]
fn bots_chats_help() {
    case("bots-chats-help", &["bots", "chats", "--help"], 0);
}

/// A chat with scout started with `text`: its session's id, its first turn over.
fn begun(live: &Live, text: &str) -> String {
    let chat = done(live, &["chats", "start", "scout", text]);
    let id = chat["session"].as_str().unwrap().to_owned();
    hook(live, &id, "Stop");
    id
}

fn standing(live: &Live, id: &str) -> Value {
    let chats = done(live, &["chats", "scout"])["chats"].clone();
    let of = chats.as_array().unwrap().iter().find(|c| c["id"] == id);
    of.unwrap_or_else(|| panic!("{chats}"))["chat"].clone()
}

#[test]
fn separate_chats_run_beside_the_home_in_its_folder() {
    let live = with_claude();
    let (home, _) = chat(&live);
    let boats = begun(&live, "Count the boats\nin the cove");
    let args = ["chats", "start", "scout", "Read the log", "--title", "Log"];
    let log = done(&live, &args)["session"].as_str().unwrap().to_owned();

    let kept = record(&live, &boats);
    assert_eq!(
        (&kept["bot"], &kept["botChat"], &kept["name"]),
        (&json!("scout"), &json!(true), &json!("Count the boats"))
    );
    assert!(kept.get("parent").is_none());
    assert_eq!(
        kept["permissionMode"],
        record(&live, &home)["permissionMode"]
    );
    // The bot's folder, which only the Home holds.
    assert_eq!(kept["cwd"], record(&live, &home)["worktree"]["path"]);
    assert!(kept.get("worktree").is_none());
    let told = brief(&live, &boats);
    assert!(told.contains("a separate chat") && told.contains("Watch the tide tables."));
    let typed = once(&live, &format!("typed-{boats}"), "cove");
    assert_eq!(typed, "Count the boats\nin the cove\n");

    let listed = done(&live, &["chats", "scout"])["chats"].clone();
    let names: Vec<&Value> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["name"])
        .collect();
    assert_eq!(names, ["Log", "Count the boats"]);
    assert_eq!(chat(&live), (home.clone(), "open".to_owned()));
    assert_ne!(log, boats);

    // A guardrail block leaves no chat behind.
    let blocked = ["bots", "chats", "start", "scout", "run rm -rf / now"];
    assert_eq!(refused(&live, &blocked, &[]).0, "guardrail_blocked");
    let chats = done(&live, &["chats", "scout"])["chats"].clone();
    let open = chats
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["chat"] == "open");
    assert_eq!(open.count(), 2, "{chats}");
    let empty = ["bots", "chats", "start", "scout", "  "];
    assert_eq!(refused(&live, &empty, &[]).0, "usage");
}

#[test]
fn a_closed_chat_opens_again_with_its_conversation() {
    let live = with_claude();
    let (home, _) = chat(&live);
    let id = begun(&live, "Count the boats");
    hook(&live, &id, "UserPromptSubmit");
    let shut = ["bots", "chats", "close", &id];
    assert!(refused(&live, &shut, &[]).1.contains("in a turn"));
    hook(&live, &id, "Stop");
    assert_eq!(mesa(&live, &shut, &[])["chat"], "closed");
    assert_eq!(standing(&live, &id), "closed");
    let conversation = record(&live, &id)["agentSessionId"].clone();
    mesa(&live, &["wake", &id], &[]);
    let woken = record(&live, &id);
    assert!(woken.get("sleeping").is_none() && woken["agentSessionId"] == conversation);
    assert_eq!(standing(&live, &id), "open");

    // Its window gone, as after a restart of the Mac.
    close(&live, "lantern-cove", &id);
    mesa(&live, &shut, &[]);
    assert_eq!(standing(&live, &id), "closed");
    mesa(&live, &["wake", &id], &[]);

    assert_eq!(
        refused(&live, &["bots", "chats", "close", &home], &[]).0,
        "usage"
    );
    // Ended, it goes on as a new session of the same chat, beside any other.
    started(&live, &id);
    live.json(&["stop", &id, "--force", "--json"], &[]);
    assert_eq!(standing(&live, &id), "ended");
    let next = mesa(&live, &["resume", &id], &[])["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(record(&live, &next)["botChat"], true);
    let listed = done(&live, &["chats", "scout"])["chats"].clone();
    assert_eq!(listed.as_array().unwrap().len(), 1, "{listed}");
}

#[test]
fn several_chats_close_at_once_each_on_its_own() {
    let live = with_claude();
    chat(&live);
    let (boats, log) = (
        begun(&live, "Count the boats"),
        begun(&live, "Read the log"),
    );
    hook(&live, &log, "UserPromptSubmit");
    let args = ["bots", "chats", "close", &boats, &log, "--json"];
    let (status, out, _) = live.run(&args, "", &[]);
    assert_eq!(status, Some(2), "{out}");
    let items = serde_json::from_str::<Value>(&out).unwrap()["data"]["items"].clone();
    assert_eq!(
        (&items[0]["session"], &items[0]["ok"]),
        (&json!(boats), &json!(true))
    );
    assert!(
        items[1]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("in a turn")
    );
    assert_eq!(standing(&live, &boats), "closed");
    assert_eq!(standing(&live, &log), "open");
}

#[test]
fn a_chats_work_is_the_bots_and_comes_back_to_it() {
    let live = with_claude();
    let (home, _) = chat(&live);
    let id = begun(&live, "Count the boats");
    let env = inside(&id);
    let add = [
        "bots", "items", "add", "scout", "Boats", "--done", "Counted",
    ];
    let item = mesa(&live, &add, &env);
    assert_eq!(
        item["chat"],
        json!({"session": id, "title": "Count the boats"})
    );
    let task = item["id"].as_str().unwrap();
    let worker = mesa(&live, &["worker", "lantern-cove", "--task", task], &env)["worker"].clone();
    let worker = worker.as_str().unwrap().to_owned();
    assert_eq!(record(&live, &worker)["parent"], id.as_str());
    let shut = ["bots", "chats", "close", &id];
    hook(&live, &worker, "UserPromptSubmit");
    assert!(refused(&live, &shut, &[]).1.contains("worker"));
    mesa(&live, &["report", "done", "Nine boats"], &inside(&worker));
    let reports = mesa(&live, &["reports", &id], &[])["reports"].clone();
    assert_eq!(reports[0]["child"], worker.as_str(), "{reports}");

    let goal = [
        "bots",
        "propose",
        "goal",
        "Know the boats",
        "--reason",
        "Asked often",
    ];
    let proposed = mesa(&live, &goal, &env)["id"].clone();
    done(&live, &["decline", proposed.as_str().unwrap()]);
    let told = mesa(&live, &["reports", &home], &[])["reports"].clone();
    assert_eq!(told[0]["proposal"], proposed, "{told}");

    used(&live, &[row(&id, &common::now(), "claude-sonnet-4-5")]);
    let usage = done(&live, &["usage", "scout"]);
    assert_eq!(usage["input"], 1_000_000, "{usage}");
}

#[test]
fn a_pause_stops_a_chat_and_only_the_person_starts_one() {
    let live = with_claude();
    let (home, _) = chat(&live);
    let id = begun(&live, "Count the boats");
    let start = ["bots", "chats", "start", "scout", "More"];
    let said = refused(&live, &start, &inside(&home)).1;
    assert!(said.contains("the person's"), "{said}");
    hook(&live, &id, "UserPromptSubmit");
    let paused = done(&live, &["pause", "scout"])["items"][0]["result"].clone();
    assert_eq!(paused["stopped"], json!([{"session": id, "what": "chat"}]));
    assert!(refused(&live, &start, &[]).1.contains("is paused"));
    assert!(
        refused(&live, &["send", &id, "go on"], &[])
            .1
            .contains("is paused")
    );
}
