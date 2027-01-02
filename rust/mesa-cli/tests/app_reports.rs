//! The app cases of `mesa reports` (tests/cases), each run by tests/common.

use crate::common;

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
        assert!(!stop(&live).contains("News from"));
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
        assert!(said.contains("News from"), "{said}");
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

// News reaches a parent with no "Stop hook reported a problem", and never on top of a question it
// asked the person.
mod parent_news {
    use super::common::Live;
    use serde_json::{Value, json};

    const PARENT: &str = "p1a2b3c4";
    const NATIVE: &str = "4b1c0de0-0000-4000-8000-000000000001";
    const QUESTION: &str = "Two ways to sort the tides.\n\n**Shall we go with A?**";
    const LOG: &str = ".mesa/default/sessions/events/p1a2b3c4.jsonl";

    /// No access to the parent's pane, even while idle.
    fn family(agent: &str) -> Live {
        let live = Live::new();
        live.tool("claude", "echo '[]'");
        live.tool("tmux", r#"echo "$*" >> "$HOME/unexpected"; exit 97"#);
        live.session(PARENT, json!({"agent": agent, "agentSessionId": NATIVE}));
        let ended = "2026-01-01T11:00:00.000Z";
        live.session(
            "c3c3c3c3",
            json!({"parent": PARENT, "endedAt": ended,
                "lastState": {"state": "done", "confidence": 1, "at": ended, "source": "mesa"}}),
        );
        live.write(
            ".mesa/default/reports.json",
            &json!({"since": "2026-01-01T09:00:00.000Z"}).to_string(),
        );
        live
    }

    /// What the parent's hook prints for `event`.
    fn hook(live: &Live, agent: &str, event: &str, reply: &str) -> String {
        let payload = json!({"session_id": NATIVE, "hook_event_name": event,
            "conversationId": NATIVE, "hookEventName":event, "invocationNum": 2,
            "stop_hook_active": false, "last_assistant_message": reply});
        let (status, out, err) = live.run(
            &["hook", agent, "--continues"],
            &payload.to_string(),
            &[("MESA_SESSION_ID", PARENT)],
        );
        assert_eq!(status, Some(0), "{out}{err}");
        out
    }

    fn deliver(live: &Live) -> Value {
        live.json(&["reports", "--deliver", "--json"], &[])["data"]["deliveries"].clone()
    }

    fn pending(live: &Live) -> usize {
        let listed = live.json(&["reports", "--json"], &[]);
        listed["data"]["reports"].as_array().unwrap().len()
    }

    #[test]
    fn claude_gets_it_at_its_stop_as_context() {
        let live = family("claude");
        let said: Value = serde_json::from_str(&hook(&live, "claude", "Stop", "Sorted.")).unwrap();
        assert!(said.get("decision").is_none(), "{said}");
        let output = &said["hookSpecificOutput"];
        assert_eq!(output["hookEventName"], "Stop");
        let news = output["additionalContext"].as_str().unwrap();
        assert!(news.starts_with("[mesa] News from your child sessions"));
        assert!(news.contains("c3c3c3c3 ("), "{news}");
        assert!(live.read(LOG).contains("StopContinued"));
        assert_eq!(pending(&live), 0);
    }

    #[test]
    fn terminal_delivery_keeps_news_until_the_parent_can_take_it() {
        for agent in ["codex", "claude", "antigravity"] {
            let live = family(agent);
            let held = deliver(&live);
            assert_eq!(held[0]["status"], "waiting", "{held}");
            assert!(held[0]["reason"].as_str().unwrap().contains("hook"));
            assert_eq!(pending(&live), 1);
            let said = hook(&live, agent, "Stop", "Sorted.");
            assert!(said.contains("c3c3c3c3 ("), "{said}");
            assert!(live.read(LOG).contains("StopContinued"));
            assert_eq!(pending(&live), 0);
            assert_eq!(deliver(&live), json!([]));
            assert!(!live.home.join("unexpected").exists());

            let live = family(agent);
            assert_eq!(deliver(&live)[0]["status"], "waiting");
            let event = if agent == "antigravity" {
                "PreInvocation"
            } else {
                "PostToolUse"
            };
            let mid = hook(&live, agent, event, "");
            assert!(mid.contains("c3c3c3c3 ("), "{mid}");
            assert_eq!(pending(&live), 0);
            assert!(!hook(&live, agent, "Stop", "Sorted.").contains("c3c3c3c3 ("));
            assert!(!live.home.join("unexpected").exists());
        }
        let live = family("codex");
        live.idle_codex(PARENT);
        live.write(
            LOG,
            &json!({"event":"SessionIdentityAmbiguous","at":"2026-01-01T11:00:00.000Z"})
                .to_string(),
        );
        assert_eq!(deliver(&live)[0]["status"], "waiting");
        assert!(!live.home.join("native").exists());
        live.write(LOG, "");
        live.write("no-ack", "yes");
        let file = ".mesa/default/reports.json";
        let mut ledger: Value = serde_json::from_str(&live.read(file)).unwrap();
        ledger["pending"] = json!(["one","two"].map(|id| json!({"id":id,"parent":PARENT, "child":"c3c3c3c3","childName":"Tide","kind":"done","outcome":"succeeded","message":"x".repeat(6000),"at":"2026-01-01T11:00:00.000Z"})));
        live.write(file, &ledger.to_string());
        let split = deliver(&live);
        assert_eq!(split[0]["status"], "uncertain", "{split}");
        assert_eq!(split[0]["reports"], json!(["one"]));
        assert_eq!(deliver(&live)[0]["reports"], json!(["two"]));
        for ack in [true, false] {
            let live = family("codex");
            live.idle_codex(PARENT);
            if !ack {
                live.write("no-ack", "yes");
            }
            let sent = deliver(&live);
            assert_eq!(
                sent[0]["status"],
                if ack { "delivered" } else { "uncertain" },
                "{sent}"
            );
            assert!(live.read("native").contains("c3c3c3c3 ("));
            assert_eq!(deliver(&live), json!([]));
            assert!(!hook(&live, "codex", "Stop", "Sorted.").contains("c3c3c3c3 ("));
            assert_eq!(live.read("native").matches("c3c3c3c3 (").count(), 1);
            if !ack {
                let held = live.json(&["queue", "list", PARENT, "--json"], &[])["data"].clone();
                assert_eq!(held[0]["uncertain"], true, "{held}");
                live.json(
                    &["queue", "remove", held[0]["id"].as_str().unwrap(), "--json"],
                    &[],
                );
            }
            assert_eq!(pending(&live), 0);
            assert!(!live.home.join("unexpected").exists());
        }
    }

    #[test]
    fn idle_parent_recovers_only_after_its_own_confirmed_turn() {
        let live = family("codex");
        live.idle_codex(PARENT);
        let event = |name: &str, thread: &str, turn: &str| {
            json!({
                "event":name, "agent":"codex", "mesaSessionId":PARENT, "agentSessionId":thread,
                "at":"2026-01-01T11:00:00.000Z", "payload":{"session_id":thread,"turn_id":turn}
            })
        };
        let foreign = "4b1c0de0-0000-4000-8000-000000000002";
        let mut log = String::new();
        for mut e in [
            event("SessionIdentityAmbiguous", foreign, ""),
            event("SessionStart", NATIVE, ""),
            event("UserPromptSubmit", NATIVE, "turn"),
            event("Stop", NATIVE, "another"),
            event("Stop", foreign, "turn"),
            event("UserPromptSubmit", NATIVE, "fresh"),
            event("SubagentStop", NATIVE, "fresh"),
        ] {
            if e["event"] == "SubagentStop" {
                e["payload"]["agent_id"] = json!("worker");
            }
            log.push_str(&format!("{e}\n"));
            live.write(LOG, &log);
            assert_eq!(deliver(&live)[0]["status"], "waiting");
        }
        let mut child = event("Stop", NATIVE, "fresh");
        child["payload"]["agent_id"] = json!("worker");
        log.push_str(&format!("{child}\n"));
        live.write(LOG, &log);
        assert_eq!(deliver(&live)[0]["status"], "waiting");
        assert!(!live.home.join("native").exists());
        let stop = event("Stop", NATIVE, "fresh");
        let restored = format!("{log}{stop}\n");
        for marker in ["SessionIdentityChanged", "SessionIdentityAmbiguous"] {
            let later = event(marker, foreign, "");
            let guarded = if marker == "SessionIdentityChanged" {
                format!("{later}\n{restored}")
            } else {
                format!("{restored}{later}\n")
            };
            live.write(LOG, &guarded);
            assert_eq!(deliver(&live)[0]["status"], "waiting");
        }
        let continuation = event("StopContinued", NATIVE, "fresh");
        live.write(LOG, &format!("{restored}{continuation}\n"));
        assert_eq!(deliver(&live)[0]["status"], "waiting");
        for invalid in [
            format!("{restored}{stop}\n"),
            format!("{log}{continuation}\n{stop}\n"),
            format!(
                "{restored}{}\n{stop}\n",
                event("StopContinued", NATIVE, "other")
            ),
        ] {
            live.write(LOG, &invalid);
            assert_eq!(deliver(&live)[0]["status"], "waiting");
        }
        live.write(LOG, &format!("{restored}{continuation}\n{stop}\n"));
        let sent = deliver(&live);
        assert_eq!(sent[0]["status"], "delivered", "{sent}");
        assert_eq!(sent[0]["via"], "codex-queue");
        assert!(live.read("native").contains("continue the person's task"));
        assert_eq!(deliver(&live), json!([]));
        assert_eq!(live.read("native").matches("c3c3c3c3 (").count(), 1);
        assert!(!live.home.join("unexpected").exists());
    }

    fn reporting_family(agent: &str, view: &str) -> Live {
        let live = family(agent);
        live.session(
            PARENT,
            json!({"agent":agent,"agentSessionId":NATIVE,"view":view}),
        );
        for (child, provider) in [
            ("c3c3c3c3", "claude"),
            ("a1a1a1a1", "codex"),
            ("b2b2b2b2", "antigravity"),
        ] {
            live.session(child, json!({"parent":PARENT,"agent":provider,"view":view}));
            live.json(
                &["report", "done", provider, "--json"],
                &[("MESA_SESSION_ID", child)],
            );
        }
        live
    }

    fn all_children_once(text: &str) {
        for child in ["a1a1a1a1", "b2b2b2b2", "c3c3c3c3"] {
            assert_eq!(text.matches(&format!("{child} (")).count(), 1, "{text}");
        }
    }

    fn claude_wake(live: &Live, id: &str) -> (Option<i32>, String, String) {
        let path = live.home.join(".mesa/default/sessions/p1a2b3c4.wake");
        let payload = json!({"hook_event_name":"FileChanged","session_id":id,"file_path":path});
        live.run(
            &["hook", "claude", "--continues"],
            &payload.to_string(),
            &[("MESA_SESSION_ID", PARENT)],
        )
    }

    #[test]
    fn claude_rechecks_idle_and_inbox_before_taking_a_gate_without_workers() {
        let live = Live::new();
        let now = super::common::now();
        let last = json!({"state":"idle","confidence":0.8,"source":"hook","at":now});
        live.session(
            PARENT,
            json!({"agent":"claude","agentSessionId":NATIVE,"lastState":last}),
        );
        let gate = json!({
            "id":"p1a2b3c4:gate:g-1234","parent":PARENT,"child":PARENT,"childName":"gate g-1234",
            "kind":"gate","at":now,"message":"Which chart?","gate":"g-1234","task":"t-a1","option":"Buoys"
        });
        let ledger = json!({"since":now,"pending":[gate]});
        live.write(".mesa/default/reports.json", &ledger.to_string());
        assert_eq!(deliver(&live)[0]["status"], "waiting");
        let wake = || claude_wake(&live, NATIVE);
        for event in [
            "UserPromptSubmit",
            "PermissionRequest",
            "StopContinued",
            "Stop",
        ] {
            let hook = json!({"event":event,"agent":"claude","agentSessionId":NATIVE,
                "at":now,"payload":{"session_id":NATIVE},"asksPerson":event=="Stop"});
            live.write(LOG, &format!("{hook}\n"));
            assert_eq!(wake().0, Some(0), "{event}");
        }
        let stop = json!({"event":"Stop","agent":"claude","agentSessionId":NATIVE,"at":now});
        live.write(LOG, &format!("{stop}\n"));
        let inbox = ".mesa/default/session-queue.json";
        live.write(inbox, "broken");
        assert_eq!(wake().0, Some(0));
        let message = json!({"id":"m-a1","session":PARENT,"text":"Tide tables","at":now});
        live.write(inbox, &json!([message]).to_string());
        let (code, words, _) = wake();
        assert_eq!(code, Some(2));
        assert_eq!(words, "Tide tables");
        assert_eq!(pending(&live), 1);
        let (code, words, err) = wake();
        assert_eq!(code, Some(2), "{words}{err}");
        assert!(words.contains("Buoys"), "{words}");
        assert_eq!(wake().0, Some(0));
        assert_eq!(pending(&live), 0);
        let receipts = live.json(&["receipts", "--kind", "decision", "--json"], &[]);
        let receipt = &receipts["data"][0]["receipt"];
        assert_eq!(receipt["outputs"]["confidence"], 0.8, "{receipts}");
        assert_eq!(receipt["decisions"][0]["probabilities"]["idle"], 0.8);
    }

    #[test]
    fn terminal_parent_takes_each_providers_reports_once() {
        for agent in ["codex", "claude", "antigravity"] {
            let live = reporting_family(agent, "terminal");
            let signal = live.home.join(".mesa/default/sessions/p1a2b3c4.wake");
            if agent == "codex" {
                live.idle_codex(PARENT);
                for (event, thread) in [
                    ("SessionStart", "other"),
                    ("UserPromptSubmit", NATIVE),
                    ("Stop", NATIVE),
                ] {
                    let payload =
                        json!({"session_id":thread,"turn_id":"one","hook_event_name":event});
                    let (status, out, err) = live.run(
                        &["hook", "codex", "--json"],
                        &payload.to_string(),
                        &[("MESA_SESSION_ID", PARENT)],
                    );
                    assert_eq!(status, Some(0), "{out}{err}");
                }
                assert!(live.read(LOG).contains("SessionIdentityAmbiguous"));
            }
            let state = |state: &str| {
                let last =
                    json!({"state":state,"confidence":1,"source":"hook","at":super::common::now()});
                live.session(
                    PARENT,
                    json!({"agent":agent,"agentSessionId":NATIVE,"lastState":last}),
                )
            };
            for waiting in ["working", "waiting-question", "waiting-permission"] {
                state(waiting);
                assert_eq!(deliver(&live)[0]["status"], "waiting");
                assert!(!signal.exists() && !live.home.join("native").exists());
            }
            state("idle");
            let sent = deliver(&live);
            if agent == "codex" {
                assert_eq!(sent[0]["via"], "codex-queue", "{sent}");
                all_children_once(&live.read("native"));
            } else {
                assert_eq!(sent[0]["status"], "waiting");
                assert_eq!(pending(&live), 3);
                if agent == "claude" {
                    assert!(signal.is_file());
                    let wake = |id| claude_wake(&live, id);
                    assert_eq!(wake("other").0, Some(0));
                    state("waiting-question");
                    assert_eq!(wake(NATIVE).0, Some(0));
                    state("idle");
                    let (code, words, err) = wake(NATIVE);
                    assert_eq!(code, Some(2), "{words}{err}");
                    all_children_once(&words);
                    assert_eq!(wake(NATIVE).0, Some(0));
                } else {
                    assert!(!signal.exists());
                    all_children_once(&hook(&live, agent, "PreInvocation", ""));
                }
            }
            assert_eq!(deliver(&live), json!([]));
            assert!(!live.home.join("unexpected").exists());
        }
    }

    /// The window of the parent in Chat view; typing into it is unexpected.
    const HOSTED: &str = r#"case "$*" in
  *list-windows*) printf 'mesa\t0\t@p1a2b3c4\t123\tmesa\t/\t1\t0\t\t\tlatest\n' ;;
  *show-hooks*|*set-hook*) exit 0 ;;
  *) echo "$*" >> "$HOME/unexpected"; exit 97 ;;
esac"#;

    #[test]
    fn structured_parent_takes_each_providers_reports_once() {
        use super::common::phone::{host, request};
        use std::io::Write;
        for agent in ["codex", "claude", "antigravity"] {
            let live = reporting_family(agent, "structured");
            live.tool("tmux", HOSTED);
            let event = |name: &str, asked: bool| {
                let line = json!({
                    "event":name,"at":super::common::now(),"agent":agent,"agentSessionId":NATIVE,
                    "mesaSessionId":PARENT,"payload":{"session_id":NATIVE},"asksPerson":asked
                });
                live.write(LOG, &format!("{line}\n"));
            };
            event("UserPromptSubmit", false);
            let active = deliver(&live);
            assert_eq!(active[0]["state"], "working", "{agent}: {active}");
            assert_eq!(active[0]["status"], "waiting");
            event("Stop", true);
            let held = deliver(&live);
            assert!(
                held[0]["reason"]
                    .as_str()
                    .unwrap_or_default()
                    .contains("question"),
                "{agent}: {held}"
            );
            assert_eq!(pending(&live), 3);
            event("Stop", false);
            let socket = host(&live, PARENT);
            let response = std::thread::spawn(move || {
                let (mut stream, body) = request(&socket);
                writeln!(stream, "{{\"ok\":true}}").unwrap();
                body
            });
            let sent = deliver(&live);
            assert_eq!(sent[0]["status"], "delivered", "{agent}: {sent}");
            let body = response.join().unwrap();
            assert_eq!(body["type"], "send");
            all_children_once(body["text"].as_str().unwrap());
            assert_eq!(deliver(&live), json!([]));
            assert!(!live.home.join("unexpected").exists());
        }
    }

    #[test]
    fn the_person_s_own_answer_does_not_wait_behind_the_question_it_answers() {
        use super::common::phone::{host, request};
        use std::io::Write;
        let live = Live::new();
        live.tool("claude", "echo '[]'");
        live.tool("tmux", HOSTED);
        let now = super::common::now();
        let last = json!({"state":"idle","confidence":0.8,"source":"hook","at":now});
        live.session(
            PARENT,
            json!({"agent":"claude","agentSessionId":NATIVE,"view":"structured","lastState":last}),
        );
        let gate = json!({
            "id":"p1a2b3c4:gate:g-1234","parent":PARENT,"child":PARENT,"childName":"gate g-1234",
            "kind":"gate","at":now,"message":"Which chart?","gate":"g-1234","task":"t-a1","option":"Buoys"
        });
        let done = json!({
            "id":"c3c3c3c3:done","parent":PARENT,"child":"c3c3c3c3","childName":"Charts",
            "kind":"done","at":now,"message":"Merged","outcome":"succeeded"
        });
        live.session("c3c3c3c3", json!({"parent":PARENT}));
        let ledger = json!({"since":now,"pending":[done, gate]});
        live.write(".mesa/default/reports.json", &ledger.to_string());
        let stop = json!({"event":"Stop","agent":"claude","agentSessionId":NATIVE,"at":now,
            "mesaSessionId":PARENT,"payload":{"session_id":NATIVE},"asksPerson":true});
        live.write(LOG, &format!("{stop}\n"));
        let socket = host(&live, PARENT);
        let response = std::thread::spawn(move || {
            let (mut stream, body) = request(&socket);
            writeln!(stream, "{{\"ok\":true}}").unwrap();
            body
        });
        let sent = deliver(&live);
        assert_eq!(sent[0]["status"], "delivered", "{sent}");
        let told = response.join().unwrap()["text"].to_string();
        assert!(told.contains("Buoys") && !told.contains("Merged"), "{told}");
        assert_eq!(pending(&live), 1);
    }

    #[test]
    fn it_waits_for_the_answer_to_a_question() {
        let live = family("claude");
        assert!(!hook(&live, "claude", "Stop", QUESTION).contains("News from"));
        let held = deliver(&live);
        assert_eq!(held[0]["status"], "waiting", "{held}");
        assert!(held[0]["reason"].as_str().unwrap().contains("question"));
        assert_eq!(pending(&live), 1);
        assert!(hook(&live, "claude", "UserPromptSubmit", "").contains("c3c3c3c3 ("));
        assert!(!hook(&live, "claude", "Stop", "Going with A.").contains("c3c3c3c3 ("));
    }

    #[test]
    fn an_expired_question_does_not_make_a_terminal_safe_to_type_into() {
        let live = family("claude");
        hook(&live, "claude", "Stop", QUESTION);
        let mut asked: Value = serde_json::from_str(live.read(LOG).trim()).unwrap();
        asked["at"] = json!("2026-01-01T12:00:00.000Z");
        live.write(LOG, &format!("{asked}\n"));
        let sent = deliver(&live);
        assert_eq!(sent[0]["status"], "waiting", "{sent}");
        assert_eq!(pending(&live), 1);
    }
}

// #1571: a `done` report waits for the parent's other working children, so one wake brings several.
mod done_hold {
    use super::common::Live;
    use serde_json::{Value, json};

    const PARENT: &str = "p1a2b3c4";
    const NATIVE: &str = "4b1c0de0-0000-4000-8000-000000000001";
    const FIRST: &str = "a1a1a1a1";
    const SECOND: &str = "b2b2b2b2";

    fn child(live: &Live, id: &str, state: &str) {
        live.session(
            id,
            json!({"parent": PARENT, "lastState":
                {"state": state, "confidence": 1, "at": "2026-01-01T11:00:00.000Z", "source": "hook"}}),
        );
    }

    /// An idle parent in a live window, a child that reported done, and one still working.
    fn crew() -> Live {
        let live = Live::new();
        live.tool("claude", "echo '[]'");
        let window = live.window("cat");
        live.session(
            PARENT,
            json!({"agentSessionId": NATIVE,
                "tmux": {"socket": "mesa", "session": "mesa", "window": window}}),
        );
        child(&live, FIRST, "idle");
        child(&live, SECOND, "working");
        report(&live, FIRST, "done", "Parsed the tide tables.");
        live
    }

    fn report(live: &Live, id: &str, kind: &str, text: &str) {
        let (code, out, err) = live.run(&["report", kind, text], "", &[("MESA_SESSION_ID", id)]);
        assert_eq!(code, Some(0), "{out}{err}");
    }

    fn hook(live: &Live, event: &str) -> String {
        let payload = json!({"session_id": NATIVE, "hook_event_name": event,
            "stop_hook_active": false, "last_assistant_message": "Sorted."});
        let (status, out, err) = live.run(
            &["hook", "claude", "--continues"],
            &payload.to_string(),
            &[("MESA_SESSION_ID", PARENT)],
        );
        assert_eq!(status, Some(0), "{out}{err}");
        out
    }

    fn deliver(live: &Live) -> Value {
        live.json(&["reports", "--deliver", "--json"], &[])["data"].clone()
    }

    fn listed(live: &Live) -> Value {
        live.json(&["reports", "--json"], &[])["data"]["reports"].clone()
    }

    #[test]
    fn one_done_waits_while_the_other_works() {
        let live = crew();
        let waits = listed(&live);
        assert!(
            waits[0]["heldUntil"].as_str() > waits[0]["at"].as_str(),
            "{waits}"
        );
        let sent = deliver(&live);
        assert_eq!(sent["deliveries"], json!([]), "{sent}");
        assert_eq!(sent["held"][0]["child"], FIRST);
        assert_eq!(listed(&live).as_array().unwrap().len(), 1);
    }

    #[test]
    fn the_last_one_done_brings_both_once() {
        let live = crew();
        child(&live, SECOND, "idle");
        report(&live, SECOND, "done", "Drew the tide chart.");
        let sent = deliver(&live);
        assert_eq!(sent["deliveries"][0]["status"], "waiting", "{sent}");
        let news = hook(&live, "Stop");
        assert!(news.contains(FIRST) && news.contains(SECOND), "{news}");
        assert_eq!(
            sent["deliveries"][0]["reports"].as_array().unwrap().len(),
            2
        );
        assert_eq!(listed(&live), json!([]));
        assert_eq!(deliver(&live)["deliveries"], json!([]));
    }

    #[test]
    fn a_question_takes_the_held_one_with_it() {
        let live = crew();
        report(&live, SECOND, "question", "Metres or feet?");
        let sent = deliver(&live);
        assert_eq!(sent["deliveries"][0]["status"], "waiting", "{sent}");
        let news = hook(&live, "Stop");
        assert!(news.contains(FIRST) && news.contains(SECOND), "{news}");
        assert_eq!(
            sent["deliveries"][0]["reports"].as_array().unwrap().len(),
            2
        );
    }

    #[test]
    fn the_parents_own_turn_end_brings_it() {
        let live = crew();
        hook(&live, "UserPromptSubmit");
        assert!(hook(&live, "Stop").contains("a1a1a1a1 ("));
        assert_eq!(listed(&live), json!([]));
    }

    #[test]
    fn its_task_settles_and_readies_the_next_meanwhile() {
        let live = crew();
        let task = |id: &str, more: Value| {
            let mut task = json!({"id": id, "spec": "Parse the tides", "graph": "tides", "deps": [],
                "state": "pending", "coordinator": PARENT, "createdAt": "2026-01-01T10:00:00.000Z"});
            for (k, v) in more.as_object().unwrap() {
                task[k] = v.clone();
            }
            task
        };
        let first = json!({"state": "running", "worker": FIRST,
            "startedAt": "2026-01-01T10:00:00.000Z"});
        let tasks = [
            task("t-parse000", first),
            task("t-chart000", json!({"deps": ["t-parse000"]})),
        ];
        live.write(
            ".mesa/default/tasks.json",
            &json!({"tasks": tasks}).to_string(),
        );
        let read = live.json(&["tasks", "--json"], &[]);
        let states: Vec<&Value> = read["data"]["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| &t["state"])
            .collect();
        assert_eq!(states, ["succeeded", "ready"], "{read}");
        assert!(listed(&live)[0]["heldUntil"].is_string());
    }
}
