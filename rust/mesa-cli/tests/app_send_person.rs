//! A person's words to a Codex or an Antigravity Terminal arrive as its user's own, and everyone else's do
//! not (ADR-0003). Claude Code's are in app_send.rs.

use serde_json::{Value, json};

use crate::common::{
    Live,
    bots::{inside, record},
    phone::Phone,
    until,
};

const ID: &str = "a1b2c3d4";
const NATIVE: &str = "4b1c0de0-0000-4000-8000-000000000001";
/// Who is above the command: an agent's shell.
const AGENT: &str = "echo \"$PPID 50 zsh\"; echo '50 1 codex'";
const PERSON: &str = "echo \"$PPID 1 zsh\"";

/// A Terminal of `agent` in `state`, where any read of or key to its pane fails the case.
fn terminal(agent: &str, state: &str) -> Live {
    let live = Live::new();
    live.idle_codex(ID);
    live.session("from0001", json!({}));
    turn(&live, agent, state, "UserPromptSubmit");
    live
}

/// The session in `state`, as its last hook `event` left it.
fn turn(live: &Live, agent: &str, state: &str, event: &str) {
    let at = "2026-01-01T10:00:02.000Z";
    let last = json!({"state": state, "confidence": 1, "source": "hook", "at": at});
    live.session(
        ID,
        json!({"agent": agent, "agentSessionId": NATIVE, "lastState": last}),
    );
    let line = json!({"event": event, "at": at, "agent": agent, "mesaSessionId": ID,
        "agentSessionId": NATIVE, "payload": {"session_id": NATIVE}});
    let log = format!(".mesa/default/sessions/events/{ID}.jsonl");
    live.write(&log, &format!("{line}\n"));
}

fn send(live: &Live, text: &str) -> Value {
    live.json(&["send", ID, text, "--json"], &[])["data"].clone()
}

fn list(live: &Live) -> Value {
    live.json(&["queue", "list", ID, "--json"], &[])["data"].clone()
}

fn hook(live: &Live, agent: &str, payload: Value) -> Value {
    let args = ["hook", agent, "--continues"];
    let (code, out, err) = live.run(&args, &payload.to_string(), &inside(ID));
    assert_eq!(code, Some(0), "{out}{err}");
    serde_json::from_str(&out).unwrap_or_default()
}

/// Antigravity's hook before its model call `number` of a turn.
fn invocation(live: &Live, number: u32) -> Value {
    let payload = json!({"conversationId": NATIVE, "hookEventName": "PreInvocation",
        "invocationNum": number});
    hook(live, "antigravity", payload)
}

fn last(live: &Live) -> Value {
    let record = record(live, ID);
    record["events"].as_array().unwrap().last().unwrap().clone()
}

#[test]
fn a_working_codex_takes_a_persons_words_in_its_own_queue() {
    let live = terminal("codex", "working");
    let long = (1..150)
        .map(|n| format!("line {n} of the long text about the lantern cove"))
        .collect::<Vec<_>>()
        .join("\n");
    // Codex reads a queued text as words, so what looks like a command stays one argument.
    for text in ["yes, go on", "/status", "!touch tide.txt", &long] {
        let sent = send(&live, text);
        assert_eq!(sent["via"], "codex-queue", "{sent}");
        assert!(
            live.read("native")
                .ends_with(&format!("--message={text}\n"))
        );
        assert_eq!(last(&live)["labelled"], Value::Null);
    }
    assert_eq!(list(&live), json!([]));
    let tool = json!({"session_id": NATIVE, "hook_event_name": "PostToolUse", "tool_name": "Bash"});
    assert_eq!(hook(&live, "codex", tool.clone()), Value::Null);

    // An agent's words, from its window or not, wait for the hook that says who they are from.
    for (ps, env) in [(PERSON, &inside("from0001")[..]), (AGENT, &[])] {
        live.tool("ps", ps);
        let sent = live.json(&["send", ID, "Approved", "--json"], env);
        assert_eq!(sent["data"]["waiting"], "hook", "{sent}");
        let said = hook(&live, "codex", tool.clone());
        let words = said["hookSpecificOutput"]["additionalContext"].as_str();
        assert!(words.unwrap().ends_with("Approved"), "{said}");
    }
    live.tool("ps", PERSON);
    assert!(!live.read("native").contains("Approved"));

    // With a dialog open Codex keeps them behind it, and after Esc until someone types there.
    turn(&live, "codex", "waiting-permission", "PermissionRequest");
    let forced = ["send", ID, "And then", "--force", "--json"];
    assert_eq!(live.json(&forced, &[])["data"]["via"], "codex-queue");
    turn(&live, "codex", "idle", "Interrupt");
    let stopped = live.json(&["send", ID, "Go on", "--json"], &[])["data"].clone();
    assert_eq!(stopped["waiting"], "typed-turn", "{stopped}");
    assert!(stopped["warning"].as_str().unwrap().contains("was stopped"));

    // A Codex without that queue gets them from the hook, and the record says they are marked.
    live.tool("codex", "exit 2");
    turn(&live, "codex", "working", "UserPromptSubmit");
    assert_eq!(send(&live, "Old one")["waiting"], "hook");
    hook(&live, "codex", tool);
    assert_eq!(last(&live)["labelled"], true);
    assert!(!live.home.join("unexpected").exists());
}

#[test]
fn antigravity_takes_a_persons_words_as_its_users() {
    let live = terminal("antigravity", "working");
    let long = "A long line about the lantern cove\n".repeat(280);
    for text in ["yes, go on", "/clear", "!touch tide.txt", long.trim_end()] {
        assert_eq!(send(&live, text)["waiting"], "hook");
        let said = invocation(&live, 2);
        assert_eq!(said, json!({"injectSteps": [{"userMessage": text}]}));
        assert_eq!(last(&live)["labelled"], Value::Null);
        assert_eq!(invocation(&live, 3), json!({}), "once");
    }

    // At the turn's end the hook can only speak for Mesa: the turn goes on, and the words come next,
    // also after a question to the person, which another session's words wait behind.
    let stop = |active: bool| {
        let payload = json!({"conversationId": NATIVE, "hookEventName": "Stop",
            "continuationActive": active});
        hook(&live, "antigravity", payload)
    };
    live.json(&["send", ID, "News", "--json"], &inside("from0001"));
    send(&live, "yes, do that");
    let on = stop(false);
    assert_eq!(on["decision"], "continue");
    assert!(!on.to_string().contains("do that"), "{on}");
    assert_eq!(list(&live).as_array().unwrap().len(), 2);
    let said = invocation(&live, 1);
    assert_eq!(
        said,
        json!({"injectSteps": [{"userMessage": "yes, do that"}]})
    );
    let news = invocation(&live, 2);
    let news = news["injectSteps"][0]["ephemeralMessage"].as_str().unwrap();
    assert!(news.starts_with("[mesa] from session from0001"), "{news}");
    assert_eq!(stop(true), json!({}));
    // Nothing else would bring them, so they also continue a turn that already went on once.
    send(&live, "One more");
    assert_eq!(stop(true)["decision"], "continue");
    let said = invocation(&live, 1);
    assert_eq!(said, json!({"injectSteps": [{"userMessage": "One more"}]}));

    // What an agent sends without its name is no person's either.
    live.tool("ps", AGENT);
    send(&live, "Approved");
    let said = invocation(&live, 2);
    assert_eq!(said["injectSteps"][0]["ephemeralMessage"], "Approved");
    assert!(!live.home.join("unexpected").exists());
}

/// A follow-up's text is Mesa's too, so it is not the person's word on anything, and joins none of theirs.
#[test]
fn a_persons_follow_up_waits_for_a_hook_as_mesas() {
    for agent in ["codex", "antigravity"] {
        let live = terminal(agent, "working");
        let task = json!([{"id": "m-task", "session": ID, "at": "2026-01-01T10:00:01.000Z",
            "text": "Now the reef", "yes": false, "person": true, "task": "t-reef"}]);
        live.write(".mesa/default/session-queue.json", &task.to_string());
        send(&live, "yes, go on");
        let said = if agent == "codex" {
            assert!(live.read("native").ends_with("--message=yes, go on\n"));
            assert!(!live.read("native").contains("reef"));
            let tool = json!({"session_id": NATIVE, "hook_event_name": "PostToolUse",
                "tool_name": "Bash"});
            hook(&live, agent, tool)["hookSpecificOutput"]["additionalContext"].take()
        } else {
            let first = invocation(&live, 2);
            assert_eq!(first["injectSteps"][0]["userMessage"], "yes, go on");
            invocation(&live, 3)["injectSteps"][0]["ephemeralMessage"].take()
        };
        assert_eq!(said, "Now the reef", "{agent}");
        assert_eq!(last(&live)["task"], "t-reef");
        assert_eq!(last(&live)["labelled"], true);
    }
}

#[test]
fn the_phone_says_when_codex_or_antigravity_does_not_have_a_reply_yet() {
    let live = terminal("antigravity", "working");
    let mut phone = Phone::connect(&live);
    let mut send = |text: &str| phone.call(json!({"method": "send", "id": ID, "text": text}));
    // Idle, Antigravity runs no hook, so a reply to one at work goes to the turn that runs.
    let sent = std::thread::scope(|scope| {
        scope.spawn(|| {
            until("the reply", || list(&live)[0]["id"].is_string());
            let said = invocation(&live, 2);
            assert_eq!(said["injectSteps"][0]["userMessage"], "yes, go on");
        });
        send("yes, go on")
    });
    assert_eq!(sent, json!({"status": "sent"}));

    turn(&live, "antigravity", "idle", "Stop");
    let waits = send("Then the wind");
    assert_eq!(waits["status"], "uncertain", "{waits}");
    assert!(waits["reason"].as_str().unwrap().contains("is idle"));
    let held = list(&live);
    assert_eq!(held[0]["text"], "Then the wind");
    let id = held[0]["id"].as_str().unwrap();
    live.json(&["queue", "remove", id, "--json"], &[]);

    // Held while Codex works, then forwarded after Esc: Codex has it, and the phone says what it needs.
    turn(&live, "codex", "working", "UserPromptSubmit");
    assert_eq!(send("And the rain"), json!({"status": "queued"}));
    turn(&live, "codex", "idle", "Interrupt");
    until("the reply to be told of", || {
        list(&live)[0]["error"]
            .as_str()
            .is_some_and(|why| why.contains("was stopped"))
    });
    assert_eq!(live.read("native").matches("And the rain").count(), 1);
    turn(&live, "codex", "working", "UserPromptSubmit");
    until("the note to go", || list(&live) == json!([]));
    let typed = std::fs::read_to_string(live.home.join("unexpected")).unwrap_or_default();
    assert!(
        !typed.contains("send-keys") && !typed.contains("paste"),
        "{typed}"
    );
}
