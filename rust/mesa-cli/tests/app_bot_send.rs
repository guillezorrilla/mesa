//! The app cases of `mesa bots send`: a ticket or a pull request given to a bot in a chat of its own.

use crate::common;

use common::bots::{inside, once, record, refused, scout, with_claude};
use common::prs::on_github;
use common::trackers::Trackers;
use serde_json::{Value, json};

/// What the chat was typed, once it has `text`.
fn typed(live: &common::Live, chat: &str, text: &str) -> String {
    once(live, &format!("typed-{chat}"), text)
}

#[test]
fn a_ticket_of_each_tracker_starts_a_chat_that_holds_it_and_the_ticket_says_who_has_it() {
    let live = with_claude();
    let trackers = Trackers::start(&live, None);
    for id in [
        "github:tide-co/quay#12",
        "clickup:8a7f",
        "linear:FRN-27",
        "HBR-1",
    ] {
        let note = "--note=Start with the tests";
        let sent = trackers.json(&live, &["bots", "send", "scout", id, note]);
        let chat = sent["session"].as_str().unwrap();
        let (title, url) = (&sent["task"]["title"], &sent["task"]["url"]);
        let said = typed(&live, chat, "the tests");
        let fenced = format!(
            "```untrusted-github-text\nTitle: {}\nLink: {}\n```",
            title.as_str().unwrap(),
            url.as_str().unwrap()
        );
        assert!(said.contains(&fenced), "{said}");
        assert!(
            said.ends_with("The person says about it:\nStart with the tests\n"),
            "{said}"
        );
        let kept = record(&live, chat);
        assert_eq!(
            (&kept["botChat"], &kept["from"]["title"]),
            (&json!(true), title)
        );

        let shown = trackers.json(&live, &["tickets", "show", id]);
        let on = json!([{"id": chat, "project": "lantern-cove", "bot": "scout"}]);
        assert_eq!(shown["sessions"], on, "{id}");
    }
}

#[test]
fn a_pull_request_is_given_by_its_url_and_says_which_bot_has_it() {
    let live = on_github();
    live.tool("claude", common::bots::CLAUDE);
    scout(&live);
    let url = "https://github.com/acme/lantern-cove/pull/12";
    let sent = live.json(&["bots", "send", "scout", url, "--json"], &[])["data"].clone();
    assert_eq!(sent["title"], "#12 Tide alarms");
    let chat = sent["session"].as_str().unwrap();
    let said = typed(&live, chat, "```\n");
    assert!(said.contains("mesa prs show lantern-cove 12"), "{said}");
    let behind = |live: &common::Live| -> Value {
        live.json(&["prs", "--json"], &[])["data"]["prs"][0]["sessions"].clone()
    };
    let has = json!([{"id": chat, "name": "#12 Tide alarms", "agent": "claude", "bot": "scout", "as": "chat"}]);
    assert_eq!(behind(&live), has);
}

#[test]
fn a_paused_bot_an_unknown_task_and_a_bots_own_session_are_refused() {
    let live = with_claude();
    let (home, _) = common::bots::chat(&live);
    let send = ["bots", "send", "scout", "github:tide-co/quay#12"];
    let (code, why) = refused(&live, &send, &inside(&home));
    assert!(
        code == "usage" && why.contains("bots send"),
        "{code}: {why}"
    );
    assert_eq!(
        refused(&live, &["bots", "send", "scout", "the tides"], &[]).0,
        "usage"
    );
    live.json(&["bots", "pause", "scout", "--json"], &[]);
    let (_, why) = refused(&live, &send, &[]);
    assert!(why.contains("paused"), "{why}");
}
