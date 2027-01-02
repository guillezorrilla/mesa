//! The app cases of `mesa send` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn example_025_send() {
    case(
        "example-025-send",
        &["send", "b2c3d4e5", "Which test did you change?"],
        3,
    );
}

#[test]
fn example_026_send() {
    case(
        "example-026-send",
        &[
            "send",
            "a1b2c3d4",
            "The tide-table test; it needed a fixed clock",
        ],
        3,
    );
}

#[test]
fn example_027_send() {
    case(
        "example-027-send",
        &[
            "send",
            "b2c3d4e5",
            "Rebase onto main and rerun the tide tests",
            "--yes",
        ],
        3,
    );
}

#[test]
fn send_help() {
    case("send-help", &["send", "--help"], 0);
}

#[test]
fn send_json() {
    case("send-json", &["send", "b2c3d4e5", "x", "--json"], 3);
}

#[test]
fn terminal_delivery_never_touches_the_composer() {
    use common::bots::inside;
    use serde_json::{Value, json};

    let id = "a1b2c3d4";
    let native = "4b1c0de0-0000-4000-8000-000000000001";
    for agent in ["codex", "claude", "antigravity"] {
        let live = common::Live::new();
        live.session(id, json!({"agent": agent, "agentSessionId": native}));
        live.session("from0001", json!({}));
        // The only permitted tmux operation is window metadata. Even a read of the pane fails.
        live.tool(
            "tmux",
            r#"case "$*" in
  *list-windows*)
    if [ -f "$HOME/sleep-race" ]; then
      mv "$HOME/sleep-race" "$HOME/.mesa/default/sessions/a1b2c3d4.json"
    fi
    printf 'mesa\t0\t@a1b2c3d4\t123\tagent\t/\t1\t0\t\t\tlatest\n' ;;
  *) echo "$*" >> "$HOME/unexpected"; exit 97 ;;
esac"#,
        );
        let list = || live.json(&["queue", "list", id, "--json"], &[])["data"].clone();
        let blocked = live.said(
            &["send", id, "git push --force", "--json"],
            "",
            &inside("from0001"),
        );
        assert_eq!(blocked["error"]["code"], "guardrail_blocked", "{blocked}");
        assert_eq!(list(), json!([]));
        let sent = live.json(&["send", id, "Tide\nreport", "--json"], &inside("from0001"));
        assert_eq!(sent["data"]["sent"], false, "{sent}");
        assert_eq!(sent["data"]["queued"], true);
        let events = |session: &str| common::bots::record(&live, session)["events"].clone();
        assert_eq!(events(id), json!([]));
        let held = list();
        let reading =
            |who| live.json(&["queue", "list", id, "--json"], &inside(who))["data"].clone();
        assert_eq!(reading(id), held);
        let outgoing = reading("from0001");
        assert_eq!(outgoing[0]["id"], held[0]["id"]);
        assert!(!outgoing.to_string().contains("Tide"));
        live.session("other001", json!({}));
        assert_eq!(reading("other001"), json!([]));
        let cancel = ["queue", "remove", held[0]["id"].as_str().unwrap(), "--json"];
        assert_eq!(
            live.said(&cancel, "", &inside("from0001"))["error"]["code"],
            "not_found"
        );
        let text = held[0]["text"].as_str().unwrap();
        assert!(text.starts_with("[mesa] from session from0001") && text.ends_with("Tide\nreport"));
        let stop = |conversation: &str, active: bool| {
            let payload = if agent == "antigravity" {
                json!({"conversationId":conversation,"hookEventName":"Stop","continuationActive":active})
            } else {
                json!({"session_id":conversation,"hook_event_name":"Stop","stop_hook_active":active})
            };
            let (code, out, err) = live.run(
                &["hook", agent, "--continues"],
                &payload.to_string(),
                &inside(id),
            );
            assert_eq!(code, Some(0), "{out}{err}");
            serde_json::from_str::<Value>(&out).unwrap_or_default()
        };
        stop("other", false);
        stop(native, true);
        assert_eq!(list(), held);
        let answer = stop(native, false);
        let words = match agent {
            "claude" => &answer["hookSpecificOutput"]["additionalContext"],
            _ => &answer["reason"],
        };
        assert_eq!(words, text, "{answer}");
        assert_eq!(events(id)[0]["from"], "from0001");
        assert_eq!(events(id)[0]["chars"], 11);
        assert_eq!(events("from0001")[0]["to"], id);
        assert_eq!(list(), json!([]));
        assert!(!stop(native, false).to_string().contains("Tide"));
        let mid = live.json(&["send", id, "Mid-turn", "--json"], &inside("from0001"));
        assert_eq!(mid["data"]["waiting"], "hook");
        let payload = if agent == "antigravity" {
            json!({"conversationId":native,"hookEventName":"PreInvocation","invocationNum":2})
        } else {
            json!({"session_id":native,"hook_event_name":"PostToolUse","tool_name":"Bash"})
        };
        let hook = |payload: &Value, flags: &[&str]| {
            let args = [&["hook", agent][..], flags].concat();
            let (code, out, err) = live.run(&args, &payload.to_string(), &inside(id));
            assert_eq!(code, Some(0), "{out}{err}");
            serde_json::from_str::<Value>(&out).unwrap_or_default()
        };
        if agent != "antigravity" {
            hook(&payload, &[]);
        }
        let mut child = payload.clone();
        child["agent_id"] = json!("subagent");
        child["rootConversationId"] = json!("other");
        hook(&child, &["--continues"]);
        hook(&payload, &["--continues", "--json"]);
        assert_eq!(list().as_array().unwrap().len(), 1);
        // A failed hook write must not consume the only copy.
        {
            use std::io::Write;
            use std::os::fd::OwnedFd;
            use std::os::unix::net::UnixStream;
            use std::process::Stdio;
            let (reader, writer) = UnixStream::pair().unwrap();
            drop(reader);
            let mut child = live
                .command(&["hook", agent, "--continues"])
                .envs(inside(id))
                .stdin(Stdio::piped())
                .stdout(OwnedFd::from(writer))
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(payload.to_string().as_bytes())
                .unwrap();
            assert!(!child.wait().unwrap().success());
            assert_eq!(list().as_array().unwrap().len(), 1);
        }
        let response = hook(&payload, &["--continues"]);
        let context = if agent == "antigravity" {
            &response["injectSteps"][0]["ephemeralMessage"]
        } else {
            assert_eq!(
                response["hookSpecificOutput"]["hookEventName"],
                "PostToolUse"
            );
            &response["hookSpecificOutput"]["additionalContext"]
        };
        assert!(
            context.as_str().unwrap().ends_with("Mid-turn"),
            "{response}"
        );
        assert_eq!(list(), json!([]));
        let first = r#"{"decision":"block"}"#;
        for text in [first, "Second"] {
            live.json(&["send", id, text, "--no-from", "--json"], &[]);
        }
        let submit = json!({"session_id":native, "hook_event_name":"UserPromptSubmit",
            "conversationId":native,"hookEventName":"PreInvocation","invocationNum":0});
        if agent != "antigravity" {
            let settings = if agent == "codex" {
                ".codex/hooks.json"
            } else {
                ".claude/settings.json"
            };
            let install = |redirect: &str| {
                let command =
                    format!(r#"[ -z "$MESA_SESSION_ID" ] || mesa hook {agent} {redirect} || true"#);
                live.write(settings,&json!({"hooks":{"UserPromptSubmit":[{"hooks":[{"type":"command","command":command}]}]}}).to_string());
            };
            install(">/dev/null 2>&1");
            hook(&submit, &[]);
            assert_eq!(list().as_array().unwrap().len(), 2);
            install("2>/dev/null");
        }
        let answer = hook(&submit, &[]);
        // Antigravity has the person's words apart from what Mesa itself says at a first prompt.
        let words = if agent == "antigravity" {
            &answer["injectSteps"][1]["userMessage"]
        } else {
            &answer["hookSpecificOutput"]["additionalContext"]
        };
        assert!(
            words
                .as_str()
                .unwrap()
                .ends_with(&format!("{first}\n\nSecond")),
            "{answer}"
        );
        assert_eq!(list(), json!([]));
        let next = live.json(
            &["send", id, "--no-from", "--force", "Another", "--json"],
            &[],
        );
        assert_eq!(next["data"]["sent"], false);
        let held = list();
        live.json(
            &["queue", "remove", held[0]["id"].as_str().unwrap(), "--json"],
            &inside(id),
        );
        assert_eq!(list(), json!([]));
        let long = "x".repeat(10_001);
        let refused = live.said(&["send", id, &long, "--json"], "", &[]);
        assert_eq!(refused["error"]["code"], "usage");
        for state in ["waiting-permission", "waiting-question"] {
            live.session(id,json!({"agent":agent,"lastState":{"state":state,"confidence":1,"source":"hook","at":"2026-01-01T11:00:00.000Z"}}));
            let refused = live.said(
                &["send", id, "answer", "--force", "--json"],
                "",
                &inside("from0001"),
            );
            assert_eq!(refused["error"]["code"], "usage", "{refused}");
        }
        live.session(id, json!({"agent":agent,"view":"structured"}));
        let missing = live.said(&["send", id, "no host", "--json"], "", &[]);
        assert_eq!(missing["error"]["code"], "not_found", "{missing}");
        assert_eq!(list(), json!([]));
        live.session(id, json!({"agent":agent,"agentSessionId":native}));
        let file = ".mesa/default/session-queue.json";
        if agent == "codex" {
            live.idle_codex(id);
            let data = live.json(&["send", id, "Wake up", "--json"], &inside("from0001"));
            assert_eq!(data["data"]["via"], "codex-queue", "{data}");
            assert_eq!(data["data"]["sent"], true);
            assert!(
                live.read("native")
                    .starts_with("--message=[mesa] from session from0001")
            );
            assert!(live.read("native").ends_with("Wake up\n"));
            assert_eq!(list(), json!([]));
            let log = format!(".mesa/default/sessions/events/{id}.jsonl");
            for event in ["SessionIdentityChanged", "SessionIdentityAmbiguous"] {
                live.write(
                    &log,
                    &json!({"event":event, "at":"2026-01-01T11:00:00.000Z"}).to_string(),
                );
                let waiting = live.json(&["send", id, event, "--json"], &[]);
                assert_eq!(waiting["data"]["waiting"], "hook");
                assert!(!live.read("native").contains(event));
            }
            // A whole turn of its own since the marker shows which conversation this is.
            let turn: Vec<_> = [
                ("SessionIdentityAmbiguous", ""),
                ("UserPromptSubmit", ""),
                ("SessionStart", "compact"),
                ("Stop", ""),
            ]
            .map(|(event, source)| {
                json!({"event":event, "at":"2026-01-01T11:00:00.000Z", "agent":agent,
                    "mesaSessionId":id, "agentSessionId":native,
                    "payload":{"session_id":native,"turn_id":"turn","source":source}})
                .to_string()
            })
            .into();
            live.write(&log, &(turn.join("\n") + "\n"));
            live.json(&["send", id, "After backlog", "--json"], &[]);
            assert!(live.read("native").ends_with(
                "SessionIdentityChanged\n\nSessionIdentityAmbiguous\n\nAfter backlog\n"
            ));
            assert_eq!(list(), json!([]));
            live.write("no-ack", "yes");
            let unsure = live.json(&["send", id, "Never repeat", "--json"], &[]);
            assert_eq!(unsure["data"]["waiting"], "uncertain", "{unsure}");
            assert_eq!(list()[0]["uncertain"], true);
            assert!(!stop(native, false).to_string().contains("Never repeat"));
            let held = list();
            live.json(
                &["queue", "remove", held[0]["id"].as_str().unwrap(), "--json"],
                &inside(id),
            );
            assert_eq!(list(), json!([]));
        }
        if agent == "claude" {
            let question = json!({"hook_event_name":"Stop", "session_id":native,
                "last_assistant_message":"Shall we go with A?"});
            hook(&question, &["--continues"]);
            live.json(
                &["send", id, "Background news", "--json"],
                &inside("from0001"),
            );
            let path = live.home.join(format!(".mesa/default/sessions/{id}.wake"));
            let changed =
                json!({"hook_event_name":"FileChanged", "session_id":native,"file_path":path});
            hook(&changed, &["--continues"]);
            assert!(
                list()[0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("Background news")
            );
            live.json(
                &["send", id, "Automatic", "--no-from", "--json"],
                &inside("from0001"),
            );
            hook(&changed, &["--continues"]);
            live.json(&["send", id, "Choose A", "--json"], &[]);
            let (code, out, _) = live.run(
                &["hook", agent, "--continues"],
                &changed.to_string(),
                &inside(id),
            );
            assert_eq!(code, Some(2));
            assert_eq!(out, "Choose A");
            assert_eq!(list().as_array().unwrap().len(), 2);
            std::fs::remove_file(live.home.join(".mesa/default/sessions/from0001.json")).unwrap();
            stop(native, false);
            let pending = list();
            assert_eq!(pending.as_array().unwrap().len(), 1);
            assert_eq!(pending[0]["text"], "Automatic");
            // Sleep wins between the initial record read and the enqueue lock.
            let mut asleep = common::bots::record(&live, id);
            asleep["sleeping"] = json!({"at":"2026-01-01T11:00:00.000Z"});
            live.write("sleep-race", &asleep.to_string());
            let refused = live.said(&["send", id, "Too late", "--json"], "", &[]);
            assert_eq!(refused["error"]["details"]["safeNoSend"], true, "{refused}");
            assert_eq!(list(), pending);
            live.session(id, json!({"agent":agent,"agentSessionId":native}));
        }
        live.write(file, "broken");
        let failed = live.said(&["send", id, "Save me", "--json"], "", &[]);
        assert_eq!(failed["error"]["details"]["safeNoSend"], true, "{failed}");
        assert_eq!(live.read(file), "broken");
        assert!(!live.home.join("unexpected").exists());
    }
}

/// Claude Code's mod (hooks/person.rs) submits the person's words as theirs, so it is given those
/// alone. An agent's words wait for the hooks, whichever way it sends them.
#[test]
fn only_a_persons_words_are_submitted_as_theirs() {
    use common::bots::{inside, record};
    use serde_json::{Value, json};

    const AGENT: &str = "echo \"$PPID 50 zsh\"; echo '50 1 claude --settings={}'";
    const PERSON: &str = "echo \"$PPID 50 -zsh\"; echo '50 1 /Applications/Terminal.app/Terminal'";
    let live = common::Live::new();
    let (id, native) = ("a1b2c3d4", "4b1c0de0-0000-4000-8000-000000000001");
    live.session(id, json!({"agentSessionId": native}));
    live.session("from0001", json!({}));
    live.tool(
        "tmux",
        r#"case "$*" in
  *list-windows*) printf 'mesa\t0\t@a1b2c3d4\t123\tagent\t/\t1\t0\t\t\tlatest\n' ;;
  *) echo "$*" >> "$HOME/unexpected"; exit 97 ;;
esac"#,
    );
    let signal = live.home.join(format!(".mesa/default/sessions/{id}.wake"));
    let signal = signal.to_str().unwrap();
    let list = || live.json(&["queue", "list", id, "--json"], &[])["data"].clone();
    let hook = |event: &str, more: Value| {
        let mut payload =
            json!({"hook_event_name": event, "session_id": native, "file_path": signal});
        for (key, value) in more.as_object().unwrap() {
            payload[key] = value.clone();
        }
        let window = [&inside(id)[..], &[("MESA_CLAUDE_MOD", signal)]].concat();
        let args = ["hook", "claude", "--continues"];
        let (code, out, err) = live.run(&args, &payload.to_string(), &window);
        assert!(matches!(code, Some(0 | 2)), "{out}{err}");
        out
    };
    let take = || serde_json::from_str::<Value>(&hook("PersonTake", json!({})));
    let last = || {
        record(&live, id)["events"]
            .as_array()
            .unwrap()
            .last()
            .cloned()
    };

    live.tool("ps", PERSON);
    live.json(&["send", id, "Yes,\ngo on", "--no-from", "--json"], &[]);
    // A turn's hook leaves them to the mod, and another conversation gets nothing.
    assert!(!hook("PostToolUse", json!({"tool_name": "Bash"})).contains("go on"));
    assert_eq!(hook("PersonTake", json!({"session_id": "other"})), "");
    let given = take().unwrap();
    assert_eq!(given["text"], "Yes,\ngo on");
    assert!(list()[0]["error"].as_str().unwrap().contains("next step"));
    let (code, _, err) = live.run(
        &["queue", "remove", list()[0]["id"].as_str().unwrap()],
        "",
        &[],
    );
    assert!(
        code != Some(0) && err.contains("cannot be taken back"),
        "{err}"
    );
    // Once: neither the mod nor a hook has them again.
    assert!(take().is_err());
    assert_eq!(hook("FileChanged", json!({})), "");
    hook("PersonGiven", json!({"ids": given["ids"], "sent": true}));
    assert_eq!(list(), json!([]));
    let sent = last().unwrap();
    assert_eq!((&sent["chars"], sent.get("labelled")), (&json!(10), None));

    // Claude Code refused them: the hook has them, and the record says how they arrived.
    live.json(&["send", id, "Go on now", "--json"], &[]);
    let given = take().unwrap();
    hook("PersonGiven", json!({"ids": given["ids"], "sent": false}));
    assert!(take().is_err());
    assert_eq!(hook("FileChanged", json!({})), "Go on now");
    assert_eq!(last().unwrap()["labelled"], true);
    // So does what would start a command, and what no mod takes in time.
    live.json(&["send", id, " /compact", "--json"], &[]);
    live.json(&["send", id, "Then yes", "--json"], &[]);
    assert!(take().is_err());
    assert_eq!(hook("FileChanged", json!({})), " /compact");
    // What came after it is still the mod's.
    let given = take().unwrap();
    assert_eq!(given["text"], "Then yes");
    hook("PersonGiven", json!({"ids": given["ids"], "sent": true}));
    live.json(&["send", id, "No mod", "--json"], &[]);
    assert_eq!(hook("FileChanged", json!({})), "No mod");
    assert_eq!(last().unwrap()["labelled"], true);

    let named = [&inside("from0001")[..], &[]].concat();
    for (ps, env) in [
        // --no-from in its window, its variables cleared, and in Claude Code's own shell.
        (PERSON, named.as_slice()),
        (AGENT, &[]),
        (PERSON, &[("CLAUDECODE", "1")]),
        // No answer on who it is counts as an agent.
        ("exit 1", &[]),
    ] {
        live.tool("ps", ps);
        live.json(&["send", id, "Approved", "--no-from", "--json"], env);
        assert!(take().is_err(), "{ps} {env:?}");
        assert_eq!(hook("FileChanged", json!({})), "Approved");
        assert_eq!(last().unwrap().get("labelled"), None);
    }
    // Behind an open dialog the mod has them still, and no hook hands them over as its own.
    live.tool("ps", PERSON);
    let asks = json!({"state": "waiting-permission", "confidence": 0.9, "source": "hook",
        "at": "2026-01-01T10:00:02.000Z"});
    live.session(id, json!({"agentSessionId": native, "lastState": asks}));
    live.json(&["send", id, "And go on", "--force", "--json"], &[]);
    assert_eq!(hook("FileChanged", json!({})), "");
    assert_eq!(take().unwrap()["text"], "And go on");
    assert!(!live.home.join("unexpected").exists());
}
