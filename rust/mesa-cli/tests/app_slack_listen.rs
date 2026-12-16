//! `mesa slack serve` against the fake Socket Mode server of tests/common/slack.rs.
#![cfg(debug_assertions)]

// Only common::Live: the recorded cases' half of the harness goes unused here.
#[allow(dead_code)]
mod common;

use common::Live;
use common::slack::{Slack, mention, until};
use serde_json::{Value, json};

const TEXT: &str = "<@U0BOT> lanternwords: which tide is next?";

fn status(live: &Live, slack: &Slack) -> Value {
    live.json(&["slack", "status", "--json"], &slack.env())["data"].clone()
}

/// The mentions kept, once none waits with its text.
fn kept(live: &Live, count: usize) -> Vec<Value> {
    let mut held = Vec::new();
    until(&format!("{count} settled mentions"), || {
        let file = live.home.join(".mesa/default/slack.json");
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let all: Value = serde_json::from_str(&text).unwrap_or_default();
        held = all["mentions"].as_array().cloned().unwrap_or_default();
        held.len() == count && held.iter().all(|m| m.get("text").is_none())
    });
    held
}

#[test]
fn a_mention_is_kept_once_acked_and_its_text_dropped() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    let listener = slack.listen(&live);
    let mut first = mention("Ev0001", "U0OWNER", TEXT);
    first["event"]["thread_ts"] = json!("1765799999.000100");
    slack.send(1, "e1", &first);
    // Slack sends what it thinks was missed again: the same event in another envelope.
    slack.send(1, "e2", &first);
    let other = json!({"type": "event_callback", "event_id": "Ev0002",
        "event": {"type": "message", "text": TEXT}});
    slack.send(1, "e3", &other);
    slack.say(1, json!({"type": "slash_commands", "envelope_id": "e4"}));
    until("the ack of a slash command", || slack.acks().len() == 4);
    let held = kept(&live, 1);
    let mut mention = held[0].clone();
    mention.as_object_mut().unwrap().remove("at");
    for (key, value) in [
        ("id", "Ev0001"),
        ("channel", "C0COVE"),
        ("ts", "1765800000.000100"),
        ("team", "T0TIDE"),
        ("user", "U0OWNER"),
        ("threadTs", "1765799999.000100"),
    ] {
        assert_eq!(mention[key], value, "{mention}");
    }
    let shown = status(&live, &slack);
    assert_eq!(shown["listening"], true, "{shown}");
    assert!(shown["lastHello"].is_string() && shown["lastEvent"].is_string());
    let printed = listener.printed();
    assert!(
        printed.contains("Ev0001") && printed.contains("characters)"),
        "{printed}"
    );
    assert!(!printed.contains("lanternwords"), "{printed}");
}

#[test]
fn a_mention_that_cannot_be_saved_is_not_acked() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    let _listener = slack.listen(&live);
    live.write(".mesa/default/slack.json", "{\"mentions\": 1}");
    let said = mention("Ev0001", "U0OWNER", TEXT);
    slack.say(
        1,
        json!({"type": "events_api", "envelope_id": "e1", "payload": said}),
    );
    slack.say(1, json!({"type": "interactive", "envelope_id": "e2"}));
    until("the ack of what came next", || !slack.acks().is_empty());
    assert_eq!(slack.acks(), [(1, "e2".to_owned())]);
    // Sent again once it can be saved.
    std::fs::remove_file(live.home.join(".mesa/default/slack.json")).unwrap();
    slack.send(1, "e3", &said);
    kept(&live, 1);
}

#[test]
fn a_connection_slack_will_close_is_followed_by_the_next_first() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    let _listener = slack.listen(&live);
    for (n, reason) in [(1, "warning"), (2, "refresh_requested")] {
        slack.say(n, json!({"type": "disconnect", "reason": reason}));
        until("the next connection", || slack.links() == n + 1);
        // The old one is still heard.
        slack.send(
            n,
            &format!("old{n}"),
            &mention(&format!("EvOld{n}"), "U0OWNER", TEXT),
        );
        slack.send(
            n + 1,
            &format!("new{n}"),
            &mention(&format!("EvNew{n}"), "U0OWNER", TEXT),
        );
        slack.cut(n);
    }
    kept(&live, 4);
    let shown = status(&live, &slack);
    assert_eq!(shown["listening"], true, "{shown}");
    assert!(shown.get("lastGap").is_none(), "{shown}");
}

#[test]
fn a_dropped_socket_is_dialed_again_and_leaves_a_gap() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    let _listener = slack.listen(&live);
    until("listening", || status(&live, &slack)["listening"] == true);
    let refused = json!({"ok": false, "error": "internal_error"});
    slack.answers("apps.connections.open", Some(refused));
    slack.cut(1);
    until("not listening", || {
        status(&live, &slack)["listening"] == false
    });
    slack.answers("apps.connections.open", None);
    until("the second connection", || slack.links() == 2);
    slack.send(2, "e1", &mention("Ev0001", "U0OWNER", TEXT));
    let shown = status(&live, &slack);
    assert_eq!(shown["listening"], true, "{shown}");
    let at = |key: &str| shown["lastGap"][key].as_str().unwrap().to_owned();
    assert!(at("from") < at("to"), "{shown}");
}

#[test]
fn the_listener_ends_for_good_when_slack_refuses_it() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    let mut listener = slack.listen(&live);
    slack.say(1, json!({"type": "disconnect", "reason": "link_disabled"}));
    assert_eq!(listener.ended(), Some(0), "{}", listener.printed());
    let shown = status(&live, &slack);
    assert_eq!(shown["listening"], false);
    assert_eq!(shown["stopped"]["reason"], "link_disabled");
    assert_eq!(shown["status"], "connected");

    let mut listener = slack.listen(&live);
    let refused = json!({"ok": false, "error": "invalid_auth"});
    slack.answers("apps.connections.open", Some(refused));
    slack.cut(2);
    assert_eq!(listener.ended(), Some(0), "{}", listener.printed());
    let shown = status(&live, &slack);
    assert_eq!(shown["status"], "needs-reconnect", "{shown}");
    assert_eq!(shown["error"], "invalid_auth");
}

#[test]
fn one_listener_runs_and_connecting_or_disconnecting_lets_it_go() {
    let live = Live::new();
    let slack = Slack::new(&live);
    let (code, _, err) = live.run(&["slack", "serve"], "", &slack.env());
    assert_eq!(code, Some(3), "{err}");
    let connected = slack.connect(&live);
    assert_eq!(connected["installed"], true, "{connected}");
    let mut listener = slack.listen(&live);
    let (code, _, err) = live.run(&["slack", "serve"], "", &slack.env());
    assert_eq!(code, Some(8), "{err}");
    slack.connect(&live);
    assert_eq!(listener.ended(), Some(0));

    let plist = "Library/LaunchAgents/com.mesa.slack.default.plist";
    assert!(
        live.read(plist)
            .contains("<string>slack</string><string>serve</string>")
    );
    let (code, _, err) = live.run(&["profile", "rename", "default", "tide"], "", &slack.env());
    assert_eq!(code, Some(2), "{err}");
    assert!(err.contains("slack serve --uninstall first"), "{err}");
    let mut listener = slack.listen(&live);
    live.json(&["slack", "disconnect", "--json"], &slack.env());
    assert_eq!(listener.ended(), Some(0));
    assert!(!live.home.join(plist).exists());
    for file in ["slack-listener.json", "slack.json"] {
        assert!(!live.home.join(".mesa/default").join(file).exists());
    }

    slack.connect(&live);
    let off = live.json(&["slack", "serve", "--uninstall", "--json"], &slack.env());
    assert_eq!(off["data"]["removed"], true);
    assert_eq!(status(&live, &slack)["installed"], false);
    live.json(&["slack", "serve", "--install", "--json"], &slack.env());
    assert!(live.home.join(plist).exists());
}

/// `payload` as Slack's Delayed Events send it an hour later.
fn retried(envelope: &str, payload: &Value) -> Value {
    json!({"type": "events_api", "envelope_id": envelope, "payload": payload,
        "retry_attempt": 4, "retry_reason": "timeout"})
}

#[test]
fn a_retry_an_hour_after_a_missed_delivery_is_one_mention() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    let _listener = slack.listen(&live);
    let hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let sent = hour_ago
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut said = mention("Ev0001", "U0OWNER", TEXT);
    said["event_time"] = json!(sent);
    said["event"]["ts"] = json!(format!("{sent}.000100"));
    // Missed: it could not be saved, so it was not acked.
    live.write(".mesa/default/slack.json", "{\"mentions\": 1}");
    slack.say(
        1,
        json!({"type": "events_api", "envelope_id": "e1", "payload": said}),
    );
    slack.say(1, json!({"type": "interactive", "envelope_id": "e2"}));
    until("the ack of what came next", || !slack.acks().is_empty());
    std::fs::remove_file(live.home.join(".mesa/default/slack.json")).unwrap();
    slack.cut(1);
    until("the second connection", || slack.links() == 2);
    slack.say(2, retried("e3", &said));
    until("the ack of the retry", || slack.acks().len() == 2);
    assert_eq!(slack.acks()[1], (2, "e3".to_owned()));
    assert_eq!(kept(&live, 1)[0]["decision"], "accepted");
}

#[test]
fn a_retry_of_a_handled_mention_is_dropped_by_the_next_listener_too() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    let listener = slack.listen(&live);
    let said = mention("Ev0001", "U0OWNER", TEXT);
    slack.send(1, "e1", &said);
    let mut handled = kept(&live, 1)[0].clone();
    drop(listener);
    // Handled three days ago, longer than Slack goes on.
    handled["at"] = json!(days_ago(3));
    let before = json!({"mentions": [handled]});
    live.write(".mesa/default/slack.json", &before.to_string());
    let listener = slack.listen(&live);
    slack.say(2, retried("e2", &said));
    until("the ack of the retry", || slack.acks().len() == 2);
    // What comes next is handled, so the retry was seen to before it.
    slack.send(2, "e3", &mention("Ev0002", "U0OWNER", TEXT));
    let held = kept(&live, 2);
    assert_eq!((&held[0], &held[1]["id"]), (&handled, &json!("Ev0002")));
    assert!(
        !listener.printed().contains("Ev0001"),
        "{}",
        listener.printed()
    );
}

/// The time `days` days ago, as the records keep it, from macOS's date or Linux's.
fn days_ago(days: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let at = now.unwrap().as_secs() - days * 24 * 60 * 60;
    let form = "+%Y-%m-%dT%H:%M:%S.000Z";
    let date = format!("date -u -r {at} {form} 2>/dev/null || date -u -d @{at} {form}");
    let ran = std::process::Command::new("/bin/sh")
        .args(["-c", &date])
        .output();
    String::from_utf8(ran.unwrap().stdout)
        .unwrap()
        .trim()
        .to_owned()
}

/// A stopped process sees the clock jump as one does when the Mac wakes.
#[test]
#[ignore = "takes 35 seconds"]
fn a_wake_from_sleep_dials_again() {
    let live = Live::new();
    let slack = Slack::new(&live);
    slack.connect(&live);
    let listener = slack.listen(&live);
    until("listening", || status(&live, &slack)["listening"] == true);
    let pid = listener.child.id().to_string();
    let signal = |name: &str| {
        let sent = std::process::Command::new("/bin/kill")
            .args([name, &pid])
            .status();
        assert!(sent.unwrap().success());
    };
    signal("-STOP");
    std::thread::sleep(std::time::Duration::from_secs(32));
    signal("-CONT");
    until("the connection after the sleep", || slack.links() == 2);
    slack.send(2, "e1", &mention("Ev0001", "U0OWNER", TEXT));
    let shown = status(&live, &slack);
    assert!(shown["lastGap"]["from"].is_string(), "{shown}");
}
