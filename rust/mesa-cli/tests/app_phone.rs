//! The app cases of `mesa phone` (tests/cases), each run by tests/common.

mod bot_pages;
mod bots;
mod photos;
mod settings;

use crate::common;

use common::case;

#[test]
fn example_008_phone() {
    case("example-008-phone", &["phone", "pair"], 1);
}

#[test]
fn phone_beta_json() {
    case("phone-beta-json", &["phone", "beta", "--json"], 0);
}

#[test]
fn phone_beta_text() {
    case("phone-beta-text", &["phone", "beta"], 0);
}

#[test]
fn phone_push_json() {
    case("phone-push-json", &["phone", "push", "--json"], 0);
}

#[test]
fn phone_push_test_json() {
    case("phone-push-test-json", &["phone", "push-test", "--json"], 2);
}

#[test]
fn phone_serve_json() {
    case("phone-serve-json", &["phone", "serve", "--json"], 0);
}

#[test]
fn phone_status_help() {
    case("phone-status-help", &["phone", "status", "--help"], 0);
}

#[test]
fn phone_status_json() {
    case("phone-status-json", &["phone", "status", "--json"], 0);
}

#[test]
fn phone_unpair_help() {
    case("phone-unpair-help", &["phone", "unpair", "--help"], 0);
}

#[test]
fn phone_unpair_json() {
    case("phone-unpair-json", &["phone", "unpair", "--json"], 0);
}

#[test]
fn phone_unpair_text() {
    case("phone-unpair-text", &["phone", "unpair"], 0);
}

#[test]
fn phone_serve_pushes_only_the_changed_worker() {
    use common::phone::Phone;
    use serde_json::json;
    use std::io::Write;

    let live = common::Live::new();
    live.tool("claude", r#"echo listed >> "$HOME/listings"; echo '[]'"#);
    live.tool(
        "tmux",
        r#"case "$*" in
  *list-windows*)
    printf 'mesa\t%s\t@%s\t%s\tclaude\t/\t1\t0\t\t\tlatest\n' 0 crew1234 123 1 tide1234 124 ;;
esac"#,
    );
    live.session("crew1234", json!({}));
    let log = ".mesa/default/sessions/events/tide1234.jsonl";
    let start = json!({"at": "2026-01-01T10:00:01.000Z", "event": "UserPromptSubmit"});
    // Match the hook so the initial board read need not rewrite the worker record.
    live.session(
        "tide1234",
        json!({"parent": "crew1234", "lastState": {
            "state": "working", "at": start["at"], "confidence": 1, "source": "hook"
        }}),
    );
    live.write(log, &format!("{start}\n"));

    let started = std::time::Instant::now();
    let mut phone = Phone::connect(&live);
    let reply = phone.call(json!({"method":"sessions"}));
    let rows = reply["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{reply}");
    assert!(rows.iter().any(|row| row["id"] == "crew1234"));
    let worker = rows.iter().find(|row| row["id"] == "tide1234").unwrap();
    assert_eq!(worker["parent"], "crew1234");
    assert_eq!(worker["state"], "working", "{reply}");

    // The sessions reply establishes the watch. Only the worker's hook changes.
    let append = |event: &serde_json::Value| {
        std::fs::OpenOptions::new()
            .append(true)
            .open(live.home.join(log))
            .unwrap()
            .write_all(format!("{event}\n").as_bytes())
            .unwrap();
    };
    append(&json!({"at": "2026-01-01T10:00:01.500Z", "event": "Stop"}));
    let stopped = phone.read();
    assert_eq!(stopped["rows"][0]["state"], "idle", "{stopped}");
    let saved: serde_json::Value =
        serde_json::from_str(&live.read(".mesa/default/sessions/tide1234.json")).unwrap();
    assert_eq!(saved["lastState"]["state"], "idle");
    let listings = || live.read("listings").lines().count();
    let before = listings();
    // A stalled runner may legitimately outlive the burst window.
    if started.elapsed().as_secs() < 5 {
        assert_eq!(before, 1);
    }

    let ask = json!({"at": "2026-01-01T10:00:02.000Z", "event": "PermissionRequest",
        "payload": {"tool_name": "AskUserQuestion"}});
    append(&ask);

    let update = phone.read();
    assert_eq!(update["kind"], "update", "{update}");
    assert_eq!(update["gone"], json!([]));
    assert_eq!(update["order"], json!(["tide1234", "crew1234"]));
    assert_eq!(update["rows"].as_array().unwrap().len(), 1, "{update}");
    let changed = &update["rows"][0];
    assert_eq!(changed["id"], worker["id"]);
    assert_eq!(changed["parent"], worker["parent"]);
    assert_eq!(changed["state"], "waiting-question", "{changed}");
    assert_eq!(changed["since"], ask["at"]);
    assert!(listings() > before, "a wait needs a fresh process list");
}

#[test]
fn a_reply_reads_as_sent_only_when_claude_got_it_as_the_persons() {
    use common::{bots::inside, phone::Phone, until};
    use serde_json::json;

    let live = common::Live::new();
    let (id, native) = ("tide1234", "4b1c0de0-0000-4000-8000-000000000001");
    live.tool("claude", "echo '[]'");
    live.tool(
        "tmux",
        r#"case "$*" in
  *list-windows*) printf 'mesa\t0\t@tide1234\t123\tclaude\t/\t1\t0\t\t\tlatest\n' ;;
esac"#,
    );
    live.session(id, json!({"agent":"claude","agentSessionId":native}));
    let stop = json!({"at":"2026-01-01T10:00:01.000Z","event":"Stop"});
    live.write(
        &format!(".mesa/default/sessions/events/{id}.jsonl"),
        &format!("{stop}\n"),
    );
    let mut phone = Phone::connect(&live);
    let mut send = |text: &str| phone.call(json!({"method":"send","id":id,"text":text}));
    let wake = live.home.join(format!(".mesa/default/sessions/{id}.wake"));
    let hook = |payload: serde_json::Value| {
        let args = ["hook", "claude", "--continues"];
        let (code, out, err) = live.run(&args, &payload.to_string(), &inside(id));
        assert!(matches!(code, Some(0 | 2)), "{err}");
        out
    };
    let take = || hook(json!({"hook_event_name":"PersonTake","session_id":native}));
    let sent = std::thread::scope(|scope| {
        scope.spawn(|| {
            until("the wake signal", || wake.exists());
            let given: serde_json::Value = serde_json::from_str(&take()).unwrap();
            assert_eq!(given["text"], "Check the tide");
            hook(json!({"hook_event_name":"PersonGiven","session_id":native,
                "ids":given["ids"],"sent":true}));
        });
        send("Check the tide")
    });
    assert_eq!(sent, json!({"status": "sent"}));
    // Claude Code tells the model that what a hook says is not the person: the phone says so.
    std::fs::remove_file(&wake).unwrap();
    let labelled = std::thread::scope(|scope| {
        scope.spawn(|| {
            until("the wake signal", || wake.exists());
            let changed =
                json!({"hook_event_name":"FileChanged","session_id":native,"file_path":wake});
            assert_eq!(hook(changed), "Go on");
        });
        send("Go on")
    });
    assert_eq!(labelled["status"], "uncertain", "{labelled}");
    let reason = labelled["reason"].as_str().unwrap();
    assert!(reason.contains("marked as not from you"), "{reason}");
    // No hook answers this one, and taking it back is not a delivery.
    let kept = std::thread::scope(|scope| {
        scope.spawn(|| {
            let list = || live.json(&["queue", "list", id, "--json"], &[])["data"].clone();
            until("the queued reply", || list()[0]["id"].is_string());
            let held = list();
            live.json(
                &["queue", "remove", held[0]["id"].as_str().unwrap(), "--json"],
                &[],
            );
        });
        send("Then the wind")
    });
    assert_eq!(kept["status"], "queued", "{kept}");
    // A listener an agent started speaks for no person.
    live.tool("ps", "echo \"$PPID 50 zsh\"; echo '50 1 claude'");
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let list = || live.json(&["queue", "list", id, "--json"], &[])["data"].clone();
            until("the queued reply", || list()[0]["id"].is_string());
            assert_eq!(take(), "");
        });
        send("Approved")
    });
}

#[test]
fn phone_serve_searches_beyond_the_live_chat_window() {
    use common::phone::Phone;
    use serde_json::json;

    let live = common::Live::new();
    let id = "tide1234";
    let native = "aabbaabb-0000-4000-a000-aabbccddeeff";
    live.tool("claude", "echo '[]'");
    live.tool(
        "tmux",
        r#"case "$*" in
  *list-windows*) printf 'mesa\t0\t@tide1234\t123\tclaude\t/\t1\t0\t\t\tlatest\n' ;;
esac"#,
    );
    live.session(id, json!({"agentSessionId":native}));
    // A terminal redrawing one line can exceed the entire phone budget.
    let log = "x".repeat(2_520_632);
    live.write(&format!(".mesa/default/sessions/logs/{id}.log"), &log);
    let logged = live.json(&["logs", id, "--tail=60", "--json"], &[]);
    assert_eq!(
        logged["data"]["lines"][0].as_str().unwrap().len(),
        log.len()
    );
    let mut transcript = String::new();
    // Both prompts lack timestamps. Transcript order alone places the work between them.
    let mut say = |role: &str, content: serde_json::Value| {
        let line = json!({"type":role,"message":{"role":role,"content":content}});
        transcript += &format!("{line}\n");
    };
    for n in 0..19 {
        say("assistant", json!(format!("Route {n}")));
    }
    say(
        "assistant",
        json!([{"type":"tool_use","id":"failed","name":"Bash","input":{"command":"mesa worker missing"}}]),
    );
    say(
        "user",
        json!([{"type":"tool_result","tool_use_id":"failed","is_error":true,"content":"no project"}]),
    );
    say(
        "assistant",
        json!([{"type":"tool_use","id":"read","name":"Read","input":{"file_path":"notes"}}]),
    );
    say(
        "user",
        json!([{"type":"tool_result","tool_use_id":"read","content":"worker zz99zz99"}]),
    );
    say("assistant", json!("Route 19"));
    say("user", json!("Check the route marker"));
    say(
        "assistant",
        json!([{"type":"tool_use","id":"check","name":"Bash","input":{"command":"mesa worker marker"}}]),
    );
    say(
        "user",
        json!([{"type":"tool_result","tool_use_id":"check","content":"dispatched"}]),
    );
    say("user", json!("<command-name>/usage</command-name>"));
    say(
        "user",
        json!("<local-command-stdout>42 tokens marker</local-command-stdout>"),
    );
    say(
        "assistant",
        json!([{"type":"tool_use","id":"poll","name":"Bash","input":{"command":"poll"}}]),
    );
    say(
        "user",
        json!([{"type":"tool_result","tool_use_id":"poll","content":"worker aa11bb22"}]),
    );
    transcript += r#"{"timestamp":"2026-01-01T10:10:00.000Z","type":"assistant","message":{"role":"assistant","content":"Route 20\n\n<oai-mem-citation>\n<citation_entries>hidden-note</citation_entries>\n</oai-mem-citation>"}}
"#;
    live.write(
        &format!(".claude/projects/fixture/{native}.jsonl"),
        &transcript,
    );

    let chat = live.json(&["chat", id, "--count", "all", "--json"], &[]);
    let rows = chat["data"]["messages"].as_array().unwrap();
    let failed = &rows[rows.len() - 7]["steps"][0];
    assert_eq!(failed["status"], "failed", "{failed}");
    assert!(failed.get("workers").is_none(), "{failed}");
    let launch = &rows[rows.len() - 4];
    assert!(launch["at"].is_null(), "{launch}");
    assert_eq!(rows[rows.len() - 2]["at"], "2026-01-01T10:10:00.000Z");
    assert_eq!(launch["steps"][0]["workers"], json!(["aa11bb22"]));

    let mut phone = Phone::connect(&live);
    let detail = phone.call(json!({"method":"session","id":id,"replies":20}));
    assert_eq!(detail["tail"], json!([]));
    assert_eq!(detail["chatSearch"], true, "{detail}");
    assert_eq!(detail["more"], true, "{detail}");
    let replies = detail["replies"].as_array().unwrap();
    assert_eq!(replies.len(), 22);
    assert_eq!(replies[21]["segments"][0]["text"], "Route 1");
    assert_eq!(replies[2]["segments"][0]["text"], "Check the route marker");
    assert_eq!(detail["steps"][0]["newerMessages"], 1, "{detail}");
    assert_eq!(detail["steps"][1]["newerMessages"], 2, "{detail}");
    assert_eq!(replies[1]["from"], "you");
    assert_eq!(replies[1]["segments"][0]["text"], "/usage");
    assert_eq!(replies[1]["commandOutput"], "42 tokens marker");
    assert_eq!(replies[0]["segments"][0]["text"], "Route 20");

    let hidden = phone.call(json!({"method":"chat-search","id":id,"query":"hidden-note"}));
    assert_eq!(hidden["hits"], json!([]));
    let ordered = phone.call(json!({"method":"chat-search","id":id,"query":"marker"}));
    let authors: Vec<_> = ordered["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["from"].as_str().unwrap())
        .collect();
    assert_eq!(authors, ["command", "steps", "you"], "{ordered}");

    let found = phone.call(json!({"method":"chat-search","id":id,"query":"route 0"}));
    assert_eq!(found["hits"].as_array().unwrap().len(), 1, "{found}");
    assert_eq!(found["hits"][0]["from"], "agent");
    assert_eq!(found["hits"][0]["text"], "Route 0");
}
