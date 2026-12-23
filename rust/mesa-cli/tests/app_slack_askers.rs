//! Who may ask from Slack, checked by the listener against the fake Slack of tests/common/slack.rs.
#![cfg(debug_assertions)]

// Only common::Live: the recorded cases' half of the harness goes unused here.
#[allow(dead_code)]
mod common;

use common::slack::{Listener, Slack, mention};
use common::{Live, until};
use serde_json::{Value, json};

const TEXT: &str = "<@U0BOT> lanternwords: which tide is next?";

struct Case {
    live: Live,
    slack: Slack,
    _listener: Listener,
}

impl Case {
    fn new() -> Case {
        let live = Live::new();
        let slack = Slack::new(&live);
        slack.connect(&live);
        let listener = slack.listen(&live);
        Case {
            live,
            slack,
            _listener: listener,
        }
    }

    fn mesa(&self, args: &[&str]) -> Value {
        self.live.json(args, &self.slack.env())["data"].clone()
    }

    /// What was decided of the mention `payload`, its text gone by then.
    fn asks(&self, payload: &Value) -> Value {
        let id = payload["event_id"].as_str().unwrap();
        self.slack.send(1, &format!("e{id}"), payload);
        let mut found = Value::Null;
        until(&format!("the decision on {id}"), || {
            let text = self.live.read(".mesa/default/slack.json");
            let all: Value = serde_json::from_str(&text).unwrap();
            let held = all["mentions"].as_array().unwrap().iter();
            found = held.clone().find(|m| m["id"] == id).unwrap().clone();
            found.get("decision").is_some() && found.get("text").is_none()
        });
        assert!(!found.to_string().contains("lanternwords"), "{found}");
        found
    }

    fn says(&self, id: &str, user: &str) -> Value {
        self.asks(&mention(id, user, TEXT))
    }

    /// The private notes, once there are `count`.
    fn notes(&self, count: usize) -> Vec<std::collections::BTreeMap<String, String>> {
        let notes = || self.slack.called("chat.postEphemeral");
        until(&format!("{count} notes"), || notes().len() >= count);
        assert_eq!(notes().len(), count);
        for note in notes() {
            assert_eq!(
                (&*note["unfurl_links"], &*note["unfurl_media"]),
                ("false", "false")
            );
        }
        notes()
    }

    fn notices(&self) -> Vec<Value> {
        self.mesa(&["notifications", "--json"])
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n.get("slack").is_some())
            .cloned()
            .collect()
    }
}

#[test]
fn a_stranger_gets_one_note_and_the_person_one_notice_until_they_are_allowed() {
    let case = Case::new();
    let me = case.says("Ev0001", "U0OWNER");
    assert_eq!(
        (&me["decision"], &me["why"]),
        (&json!("accepted"), &json!("me"))
    );

    let refused = case.says("Ev0002", "U0PEBBLE");
    assert_eq!(refused["decision"], "refused");
    assert_eq!(refused["why"], "not-an-asker");
    let note = &case.notes(1)[0];
    assert_eq!(note["user"], "U0PEBBLE");
    assert_eq!(note["channel"], "C0COVE");
    assert!(!note.contains_key("thread_ts"), "{note:?}");
    assert_eq!(
        note["text"],
        "Only Wren can ask this bot. They have been told."
    );
    let notice = case.notices().remove(0);
    // A name is another's text: cleaned, and the id beside it.
    assert_eq!(
        notice["title"],
        "Pebble <!channel> (U0PEBBLE) asked from Slack, but may not"
    );
    assert_eq!(
        notice["slack"],
        json!({"channel": "https://lantern-cove.slack.com/archives/C0COVE", "allow": "U0PEBBLE"})
    );
    assert!(!notice.to_string().contains("lanternwords"), "{notice}");

    // Again within the hour: counted, and nobody is told.
    case.says("Ev0003", "U0PEBBLE");
    case.says("Ev0004", "U0OWNER");
    assert_eq!(case.notes(1).len(), 1);
    assert_eq!(case.notices().len(), 1);
    assert_eq!(
        case.mesa(&["slack", "status", "--json"])["refusedUntold"],
        1
    );

    let added = case.mesa(&["slack", "askers", "add", "U0PEBBLE", "--json"]);
    assert_eq!(
        (&added["allowed"], &added["changed"]),
        (&json!(true), &json!(true))
    );
    assert!(case.notices().is_empty());
    let allowed = case.says("Ev0005", "U0PEBBLE");
    assert_eq!(
        (&allowed["decision"], &allowed["why"]),
        (&json!("accepted"), &json!("asker"))
    );
}

#[test]
fn a_note_goes_in_the_thread_of_the_mention_and_a_name_is_escaped() {
    let case = Case::new();
    let name =
        json!({"ok": true, "user": {"profile": {"display_name": "", "real_name": "<!here> & co"}}});
    case.slack.answers("users.info", Some(name));
    let mut said = mention("Ev0001", "U0PEBBLE", TEXT);
    said["event"]["thread_ts"] = json!("1765799999.000100");
    case.asks(&said);
    let note = &case.notes(1)[0];
    assert_eq!(note["thread_ts"], "1765799999.000100");
    assert!(
        note["text"].starts_with("Only &lt;!here&gt; &amp; co can ask"),
        "{note:?}"
    );

    // No name to read: the id stands alone.
    let refused = json!({"ok": false, "error": "missing_scope"});
    case.slack.answers("users.info", Some(refused));
    case.says("Ev0002", "U0KELP");
    assert!(case.notes(2)[1]["text"].starts_with("Only its owner can ask"));
    let notices = case.notices();
    let title = "U0KELP asked from Slack, but may not";
    assert!(notices.iter().any(|n| n["title"] == title), "{notices:?}");
}

#[test]
fn another_team_is_refused_and_a_bot_ignored() {
    let case = Case::new();
    case.mesa(&["slack", "askers", "add", "U0PEBBLE", "--json"]);
    // The envelope's team is this one; the author's is what counts.
    let mut outside = mention("Ev0001", "U0PEBBLE", TEXT);
    outside["event"]["team"] = json!("T0OTHER");
    let refused = case.asks(&outside);
    assert_eq!(
        (&refused["decision"], &refused["why"]),
        (&json!("refused"), &json!("other-team"))
    );
    let notice = case.notices().remove(0);
    assert!(notice["slack"].get("allow").is_none(), "{notice}");
    case.notes(1);

    let mut no_team = mention("Ev0002", "U0OWNER", TEXT);
    no_team["event"].as_object_mut().unwrap().remove("team");
    assert_eq!(case.asks(&no_team)["why"], "other-team");
    case.notes(2);

    let ids = [
        json!("B0OTHER"),
        json!(""),
        json!("B0 odd/id"),
        json!(7),
        json!(null),
    ];
    for (n, id) in ids.into_iter().enumerate() {
        let mut by_app = mention(&format!("Ev003{n}"), "U0OWNER", TEXT);
        by_app["event"]["bot_id"] = id;
        assert_eq!(case.asks(&by_app)["decision"], "ignored", "{by_app}");
    }
    assert_eq!(case.says("Ev0004", "U0BOT")["decision"], "ignored");
    case.says("Ev0005", "U0OWNER");
    case.notes(2);
}

#[test]
fn asks_off_refuses_all_but_the_person_with_no_note() {
    let case = Case::new();
    case.mesa(&["slack", "askers", "add", "U0PEBBLE", "--json"]);
    case.mesa(&["slack", "asks", "off", "--json"]);
    let refused = case.says("Ev0001", "U0PEBBLE");
    assert_eq!(
        (&refused["decision"], &refused["why"]),
        (&json!("refused"), &json!("asks-off"))
    );
    assert_eq!(case.says("Ev0002", "U0OWNER")["decision"], "accepted");
    case.notes(0);
    assert!(case.notices().is_empty());
    let status = case.mesa(&["slack", "status", "--json"]);
    assert_eq!(
        (&status["asks"], &status["refusedUntold"]),
        (&json!(false), &json!(1))
    );
    case.mesa(&["slack", "asks", "on", "--json"]);
    assert_eq!(case.says("Ev0003", "U0PEBBLE")["decision"], "accepted");
}

#[test]
fn the_list_names_people_and_only_the_person_changes_it() {
    let case = Case::new();
    case.mesa(&["slack", "askers", "add", "U0PEBBLE", "--json"]);
    case.mesa(&["slack", "askers", "add", "U0KELP", "--json"]);
    let listed = case.mesa(&["slack", "askers", "list", "--json"]);
    assert_eq!(
        listed,
        json!({"me": {"id": "U0OWNER", "name": "Wren"}, "asks": true,
            "askers": [{"id": "U0PEBBLE", "name": "Pebble <!channel>"}, {"id": "U0KELP"}]})
    );
    // Connecting the same workspace again keeps them.
    case.slack.connect(&case.live);
    case.mesa(&["slack", "askers", "remove", "U0KELP", "--json"]);
    let run = |args: &[&str], env: &[(&str, &str)]| case.live.run(args, "", env);
    let (_, text, _) = run(&["slack", "askers", "list"], &case.slack.env());
    assert_eq!(text, "Wren (U0OWNER), you\nPebble <!channel> (U0PEBBLE)\n");
    assert_eq!(run(&["slack", "askers", "add", "wren"], &[]).0, Some(2));
    assert_eq!(
        run(&["slack", "askers", "add", "U0OWNER"], &case.slack.env()).0,
        Some(2)
    );

    case.live.session("a1b2c3d4", json!({}));
    let mut env = case.slack.env().to_vec();
    env.push(("MESA_SESSION_ID", "a1b2c3d4"));
    for args in [
        &["slack", "askers", "add", "U0KELP"][..],
        &["slack", "asks", "on"],
        &["slack", "disconnect"],
        &["slack", "serve", "--uninstall"],
        &["config", "set", "slack.askers", "[U0KELP]"],
    ] {
        let (code, _, err) = run(args, &env);
        assert_eq!(code, Some(2), "{args:?}: {err}");
        assert!(err.contains("outside a Mesa session"), "{err}");
    }
    assert_eq!(run(&["slack", "askers", "list"], &env).0, Some(0));
}
