//! The app cases of `mesa reports` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn reports_deliver_json() {
    case(
        "reports-deliver-json",
        &["reports", "--deliver", "--json"],
        0,
    );
}

#[test]
fn reports_deliver_text() {
    case("reports-deliver-text", &["reports", "--deliver"], 0);
}

#[test]
fn reports_deny_empty_reason_json() {
    case(
        "reports-deny-empty-reason-json",
        &[
            "reports", "deny", "b2c3d4e5", "--prompt", "p1", "--reason", " ", "--json",
        ],
        2,
    );
}

#[test]
fn reports_deny_unknown_json() {
    case(
        "reports-deny-unknown-json",
        &[
            "reports",
            "deny",
            "nope",
            "--prompt",
            "p1",
            "--reason",
            "Run the tide tests instead",
            "--json",
        ],
        3,
    );
}

#[test]
fn reports_allow_unknown_text() {
    case(
        "reports-allow-unknown-text",
        &[
            "reports",
            "allow",
            "nope",
            "--prompt",
            "p1",
            "--reason",
            "The task runs the tide tests",
        ],
        3,
    );
}

#[test]
fn reports_help() {
    case("reports-help", &["reports", "--help"], 0);
}

#[test]
fn reports_json() {
    case("reports-json", &["reports", "--json"], 0);
}

#[test]
fn reports_reply_help() {
    case("reports-reply-help", &["reports", "reply", "--help"], 0);
}

#[test]
fn reports_reply_json() {
    case(
        "reports-reply-json",
        &["reports", "reply", "x", "x", "--json"],
        3,
    );
}

#[test]
fn reports_reply_none_text() {
    case(
        "reports-reply-none-text",
        &["reports", "reply", "q1", "yes"],
        3,
    );
}

#[test]
fn reports_session_json() {
    case(
        "reports-session-json",
        &["reports", "abcd1234", "--json"],
        3,
    );
}

#[test]
fn reports_text() {
    case("reports-text", &["reports"], 0);
}

// #1445: an `ended` report says nothing new when its child reported done or failed, or its parent
// stopped it: it rides with the parent's next news, in `mesa reports` and at the Stop hook alike.
mod quiet_ended {
    use super::common::Live;
    use serde_json::{Value, json};

    const PARENT: &str = "p1a2b3c4";
    const ENDED: &str = "2026-01-01T11:00:00.000Z";

    fn child(live: &Live, id: &str, extra: Value) {
        let mut fields = json!({"parent": PARENT, "endedAt": ENDED,
            "lastState": {"state": "done", "confidence": 1, "at": ENDED, "source": "mesa"}});
        for (k, v) in extra.as_object().unwrap() {
            fields[k] = v.clone();
        }
        live.session(id, fields);
    }

    /// A parent, a child that reported done, one its parent stopped, and the ledger that saw the
    /// report.
    fn crew() -> Live {
        let live = Live::new();
        live.session(
            PARENT,
            json!({"agentSessionId": "4b1c0de0-0000-4000-8000-000000000001"}),
        );
        child(&live, "a1a1a1a1", json!({}));
        child(&live, "b2b2b2b2", json!({"stoppedBy": PARENT}));
        let done = json!({"id": "a1a1a1a1:done", "parent": PARENT, "child": "a1a1a1a1",
            "childName": "tide parser", "kind": "done", "at": "2026-01-01T10:30:00.000Z",
            "message": "Parsed the tide tables.", "outcome": "succeeded"});
        let ledger = json!({"since": "2026-01-01T09:00:00.000Z", "explicit": {"a1a1a1a1": done}});
        live.write(".mesa/default/reports.json", &ledger.to_string());
        live
    }

    fn stop(live: &Live) -> String {
        let payload = json!({"session_id": "4b1c0de0-0000-4000-8000-000000000001",
            "hook_event_name": "Stop", "stop_hook_active": false, "last_assistant_message": "Stopped both."});
        let (_, out, err) = live.run(
            &["hook", "claude", "--continues"],
            &payload.to_string(),
            &[("MESA_SESSION_ID", PARENT)],
        );
        format!("{out}{err}")
    }

    #[test]
    fn ride_in_the_list_and_wake_no_one_alone() {
        let live = crew();
        let listed = live.json(&["reports", "--json"], &[]);
        let reports = listed["data"]["reports"].as_array().unwrap();
        let ended: Vec<&Value> = reports.iter().filter(|r| r["kind"] == "ended").collect();
        assert_eq!(ended.len(), 2, "{listed}");
        assert!(
            ended
                .iter()
                .all(|r| r["rides"] == true && r.get("heldUntil").is_none())
        );
        assert!(!stop(&live).contains("block"));
        let delivered = live.json(&["reports", "--deliver", "--json"], &[]);
        assert_eq!(delivered["data"]["deliveries"], json!([]), "{delivered}");
    }

    #[test]
    fn go_beside_an_ended_child_with_no_report() {
        let live = crew();
        child(&live, "c3c3c3c3", json!({}));
        let listed = live.json(&["reports", "--json"], &[]);
        let quiet = |id: &str| {
            listed["data"]["reports"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["child"] == id)
                .map(|r| r["rides"] == true)
        };
        assert_eq!(
            (quiet("a1a1a1a1"), quiet("b2b2b2b2"), quiet("c3c3c3c3")),
            (Some(true), Some(true), Some(false)),
            "{listed}"
        );
        let said = stop(&live);
        assert!(said.contains("block"), "{said}");
        for id in ["a1a1a1a1", "b2b2b2b2", "c3c3c3c3"] {
            assert!(said.contains(&format!("{id} (")), "{id} missing: {said}");
        }
    }

    #[test]
    fn a_parent_stopping_its_child_marks_it() {
        let live = Live::new();
        live.session(PARENT, json!({}));
        live.session(
            "d4d4d4d4",
            json!({"parent": PARENT,
            "lastState": {"state": "working", "confidence": 1, "at": ENDED, "source": "hook"}}),
        );
        live.session(
            "e5e5e5e5",
            json!({"parent": PARENT,
            "lastState": {"state": "working", "confidence": 1, "at": ENDED, "source": "hook"}}),
        );
        let (code, out, err) = live.run(
            &["stop", "d4d4d4d4", "--json"],
            "",
            &[("MESA_SESSION_ID", PARENT)],
        );
        assert_eq!(code, Some(0), "{out}{err}");
        live.run(&["stop", "e5e5e5e5", "--json"], "", &[]);
        let record = |id: &str| -> Value {
            serde_json::from_str(&live.read(&format!(".mesa/default/sessions/{id}.json"))).unwrap()
        };
        assert_eq!(record("d4d4d4d4")["stoppedBy"], PARENT);
        assert!(record("e5e5e5e5").get("stoppedBy").is_none());
        assert!(record("e5e5e5e5").get("endedAt").is_some());
    }
}
