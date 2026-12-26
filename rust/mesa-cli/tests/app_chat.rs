//! The app cases of `mesa chat` (tests/cases), each run by tests/common.

use crate::common;

use common::case;

#[test]
fn chat_count_zero_json() {
    case(
        "chat-count-zero-json",
        &["chat", "zzzz9999", "--count", "0", "--json"],
        2,
    );
}

#[test]
fn chat_unknown_text() {
    case("chat-unknown-text", &["chat", "zzzz9999"], 3);
}

#[test]
fn example_032_chat() {
    case("example-032-chat", &["chat", "b2c3d4e5", "--count", "5"], 3);
}

#[test]
fn chat_inspectable_work() {
    use serde_json::{Value, json};
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;

    let live = common::Live::new();
    let id = "a1b2f7d8";
    let journal = format!(".mesa/default/sessions/journals/{id}.jsonl");
    let snapshot = || live.json(&["chat", id, "--json"], &[])["data"]["messages"].clone();
    let entry = |second: u8, event: Value| {
        format!(
            "{}\n",
            json!({"at": format!("2026-01-01T10:00:{second:02}.000Z"),"event":event})
        )
    };
    let prompt = r#"{"at":"2026-01-01T10:00:00.000Z","sent":{"type":"user","text":"Light the lamp"}}
"#;
    live.session(id, json!({"view":"structured"}));
    let mut log = prompt.to_owned();
    log += &entry(
        1,
        json!({"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Inspect"}}}),
    );
    live.write(&journal, &log);
    let thought = snapshot()[1]["steps"][0].clone();
    assert_eq!(thought["thinking"], "Inspect");
    log += &entry(
        2,
        json!({"type":"assistant","message":{"model":"tern","content":[{"type":"thinking","thinking":"Inspect wick"}]}}),
    );
    for n in 1..=7 {
        let (name, input) = match n {
            1 => (
                "TodoWrite",
                json!({"todos":[{"content":"Check lamp","status":"in_progress"}]}),
            ),
            4 | 5 => (
                "Edit",
                json!({"file_path":"lamp","old_string":"off","new_string":"on"}),
            ),
            _ => (
                "Bash",
                json!({"command":"ls","description":"long".repeat(9000)}),
            ),
        };
        let call = json!({"type":"tool_use","id":format!("c{n}"),"name":name,"input":input});
        log += &entry(
            n + 2,
            json!({"type":"assistant","message":{"content":[call]}}),
        );
        if n != 7 {
            let result = json!({"type":"tool_result","tool_use_id":format!("c{n}"),"is_error":n==2,"content":"a".repeat(32767)+"🌊"});
            log += &entry(n + 3, json!({"type":"user","message":{"content":[result]}}));
        }
    }
    live.write(&journal, &log);
    let before = snapshot();
    let steps = &before[1]["steps"];
    assert_eq!(steps.as_array().unwrap().len(), 8);
    assert_eq!(steps[0]["id"], thought["id"]);
    assert_eq!(steps[0]["thinking"], "Inspect wick");
    assert_eq!(steps[1]["plan"][0]["text"], "Check lamp");
    assert_eq!(steps[2]["status"], "failed");
    assert!(steps[2]["output"].as_str().unwrap().len() < 33000);
    assert!(steps[2]["input"].as_str().unwrap().len() < 33000);
    assert_eq!(steps[4]["hunk"], json!(["-off", "+on"]));
    assert_eq!(steps[5]["editGroup"], "c4");
    assert_eq!(steps[7]["status"], "running");
    assert_eq!(steps[7]["target"], "ls");
    assert!(steps[1].get("visible").is_none());
    assert!(
        steps.as_array().unwrap()[2..]
            .iter()
            .all(|s| s["visible"] == true)
    );
    assert_eq!(
        steps[7]["quietAt"].as_i64().unwrap() - steps[7]["elapsedAt"].as_i64().unwrap(),
        110000
    );
    let mut follow = live
        .command(&["chat", id, "--follow"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(follow.stdout.take().unwrap())
        .lines()
        .map(|l| serde_json::from_str::<Value>(&l.unwrap()).unwrap());
    assert_eq!(lines.next().unwrap()["messages"], before);
    log += &entry(
        20,
        json!({"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"c7","content":"ok"}]}}),
    );
    log += &entry(
        21,
        json!({"type":"assistant","message":{"content":[{"type":"text","text":"Lit"}]}}),
    );
    log += &entry(
        22,
        json!({"type":"result","duration_ms":22000,"usage":{"input_tokens":12,"output_tokens":5}}),
    );
    live.write(&journal, &log);
    let update = lines.find(|l| l["type"] == "item").unwrap();
    drop(follow.stdin.take());
    for _ in lines {}
    assert!(follow.wait().unwrap().success());
    let ended = snapshot();
    assert_eq!(update["item"], ended[1]);
    assert_eq!(ended[1]["id"], before[1]["id"]);
    assert_eq!(ended[1]["steps"][7]["output"], "ok");
    assert!(ended[1]["steps"][7].get("visible").is_none());
    assert_eq!(ended[1]["steps"][2]["visible"], true);
    assert_eq!(ended[2]["turnId"], before[0]["id"]);
    assert_eq!(ended[2]["footer"]["model"], "tern");
    assert_eq!(ended[2]["footer"]["elapsedMs"], 22000);
    assert_eq!(ended[2]["footer"]["usage"]["outputTokens"], 5);
    let reconnect = live.run(&["chat", id, "--follow"], "", &[]).1;
    assert_eq!(
        serde_json::from_str::<Value>(reconnect.lines().next().unwrap()).unwrap()["messages"],
        ended
    );

    live.session(id, json!({"view":"structured","agent":"codex"}));
    let mut codex = prompt.to_owned();
    codex += &entry(
        1,
        json!({"method":"item/reasoning/summaryTextDelta","params":{"itemId":"r","delta":"Check tide"}}),
    );
    codex += &entry(
        2,
        json!({"method":"item/completed","params":{"item":{"type":"reasoning","id":"r","summary":[{"text":"Check tide"}]}}}),
    );
    codex += &entry(
        3,
        json!({"method":"item/started","params":{"item":{"type":"commandExecution","id":"a","command":"ls"}}}),
    );
    codex += &entry(
        4,
        json!({"method":"item/commandExecution/outputDelta","params":{"itemId":"a","delta":"lamp"}}),
    );
    live.write(&journal, &codex);
    let run = snapshot()[1].clone();
    assert_eq!(run["steps"][0]["thinking"], "Check tide");
    assert_eq!(run["steps"][1]["output"], "lamp");
    assert_eq!(run["steps"].as_array().unwrap().len(), 2);
    codex += &entry(
        5,
        json!({"method":"thread/tokenUsage/updated","params":{"tokenUsage":{"total":{"inputTokens":14,"outputTokens":4}}}}),
    );
    codex += &entry(
        5,
        json!({"method":"account/rateLimits/updated","params":{"rateLimits":{"limitId":"codex","primary":{"usedPercent":100,"resetsAt":1800000000}}}}),
    );
    codex += &entry(
        5,
        json!({"method":"item/completed","params":{"item":{"type":"agentMessage","id":"status","phase":"commentary","text":"Checking the lamp"}}}),
    );
    codex += &format!(
        "{}\n",
        json!({"at":"2026-01-01T10:00:05.000Z","sent":{"type":"allow","input":{"questions":[{"question":"Which lamp?"}],"answers":{"Which lamp?":"Port"}}}})
    );
    codex += &entry(
        6,
        json!({"method":"turn/completed","params":{"turn":{"status":"failed","error":{"message":"Offline"}}}}),
    );
    live.write(&journal, &codex);
    let failed = snapshot();
    assert_eq!(failed[1]["steps"][2]["kind"], "notice");
    assert!(failed[1]["steps"][2].get("thinking").is_none());
    assert_eq!(failed[1]["steps"][3]["visible"], true);
    assert!(
        failed[1]["steps"][3]["output"]
            .as_str()
            .unwrap()
            .contains("Port")
    );
    assert_eq!(failed[2]["footer"]["resetsAt"], "2027-01-15T08:00:00.000Z");
    assert_eq!(failed[2]["footer"]["error"], "Offline");
    assert_eq!(failed[2]["footer"]["usage"]["inputTokens"], 14);
    live.session(id, json!({"view":"structured","agent":"antigravity"}));
    live.write(
        &journal,
        &(prompt.to_owned()
            + &entry(
                1,
                json!({"type":"plan","entries":[{"content":"Check wick","status":"pending"}]}),
            )),
    );
    let plan = snapshot()[1]["steps"][0].clone();
    assert_eq!(plan["plan"][0]["text"], "Check wick");
    assert!(plan.get("thinking").is_none());

    let native = "aabbaabb-0000-4000-a000-aabbccddeeff";
    live.session(
        id,
        json!({"agentSessionId":native,"endedAt":"2026-01-01T10:10:00.000Z"}),
    );
    let mut transcript = String::new();
    for n in 0..4 {
        let role = if n % 2 == 0 { "user" } else { "assistant" };
        let mut message = json!({"role":role,"content":"Same words"});
        if role == "assistant" {
            message["model"] = json!("tern");
        }
        let line = json!({"type":role,"timestamp":format!("2026-01-01T10:00:0{n}.000Z"),"message":message});
        transcript += &format!("{line}\n");
    }
    live.write(
        &format!(".claude/projects/fixture/{native}.jsonl"),
        &transcript,
    );
    let repeated = snapshot();
    assert_ne!(repeated[1]["id"], repeated[3]["id"]);
    assert_ne!(repeated[0]["turnId"], repeated[2]["turnId"]);
    assert_eq!(repeated[3]["turnId"], repeated[2]["id"]);
    assert_eq!(repeated[3]["footer"]["model"], "tern");
    assert_eq!(repeated[3]["footer"]["elapsedMs"], 1000);

    // When the journal omits a worker receipt, reconnect must retain the transcript's start card.
    live.session(id, json!({"view":"structured","agentSessionId":native}));
    let call = json!({"type":"tool_use","id":"start","name":"Bash","input":{"command":"mesa worker lamp"}});
    let thought = json!({"type":"thinking","thinking":"Again"});
    let ask =
        json!({"type":"assistant","message":{"role":"assistant","content":[thought,thought,call]}});
    let answer = json!({"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"start","content":"aa11bb22"}]}});
    let reply = json!({"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Started"}]}});
    let mut transcript = String::new();
    for (n, mut event) in [ask.clone(), answer, reply.clone()].into_iter().enumerate() {
        event["timestamp"] = json!(format!("2026-01-01T10:00:0{n}.000Z"));
        transcript += &format!("{event}\n");
    }
    live.write(
        &format!(".claude/projects/fixture/{native}.jsonl"),
        &transcript,
    );
    let empty = json!({"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"start","content":""}]}});
    live.write(
        &journal,
        &(entry(0, ask) + &entry(1, empty) + &entry(2, reply)),
    );
    let merged = snapshot();
    let steps = &merged[0]["steps"];
    assert_eq!(steps[2]["workers"], json!(["aa11bb22"]));
    assert_eq!(steps[2]["output"], "aa11bb22");
    assert_eq!(steps[0]["id"], "stream:0:0:thought");
    assert_eq!(steps[1]["id"], "stream:0:1:thought");

    // Rollouts may omit item ids. Keep public summaries distinct without inspecting encrypted content.
    live.session(
        id,
        json!({"agent":"codex","agentSessionId":native,"endedAt":"2026-01-01T10:10:00.000Z"}),
    );
    let mut rollout = String::new();
    for (n,payload) in [
        json!({"type":"reasoning","summary":[{"text":"Again"}]}),
        json!({"type":"reasoning","summary":[],"encrypted_content":"ignored"}),
        json!({"type":"web_search_call","action":{"query":"lamp"}}),
        json!({"type":"reasoning","summary":[{"text":"Again"}]}),
        json!({"type":"message","role":"assistant","content":[{"type":"output_text","text":"Ready"}]}),
    ].into_iter().enumerate(){
        let line = json!({"timestamp":format!("2026-01-01T10:00:0{n}.000Z"),"type":"response_item","payload":payload});
        rollout += &format!("{line}\n");
    }
    live.write(
        &format!(".codex/sessions/2026/01/01/rollout-2026-01-01T10-00-00-{native}.jsonl"),
        &rollout,
    );
    let native_codex = snapshot();
    let steps = &native_codex[0]["steps"];
    assert_eq!(steps[0]["thinking"], "Again");
    assert_ne!(steps[0]["id"], steps[2]["id"]);
    assert_eq!(steps[1]["input"], r#"{"query":"lamp"}"#);
    assert_eq!(steps.as_array().unwrap().len(), 3);
    assert_eq!(native_codex, snapshot());
}

#[test]
fn chat_long_history() {
    use serde_json::json;

    let live = common::Live::new();
    let id = "ab12ef34";
    let native = "aabbaabb-0000-4000-a000-aabbccddeeff";
    live.session(id, json!({"agentSessionId":native}));
    let mut transcript = String::new();
    for n in 0..108 {
        // The normal byte tail falls inside a single record before reaching 20 replies.
        if n == 104 {
            transcript += &format!("{}\n", json!({"padding":"x".repeat(2 << 20)}));
        }
        for role in ["user", "assistant"] {
            let line = json!({"type":role,"message":{"role":role,"content":format!("{role} {n}")}});
            transcript += &format!("{line}\n");
        }
    }
    live.write(
        &format!(".claude/projects/fixture/{native}.jsonl"),
        &transcript,
    );
    let page = live.json(&["chat", id, "--json"], &[]);
    let all = live.json(&["chat", id, "--count", "all", "--json"], &[]);
    assert_eq!(page["data"]["more"], true);
    assert_eq!(all["data"]["more"], false);
    let rows = &all["data"]["messages"];
    assert_eq!(rows[0]["text"], "user 0");
    assert_eq!(rows[1]["turnId"], rows[0]["id"]);
    assert_eq!(rows[215], page["data"]["messages"][39]);

    // Codex keeps pre-fork turns in the parent, which continued after the fork.
    live.session(id, json!({"agent":"codex","forkOf":native}));
    let turn = |at: &str, text: &str| {
        json!({
            "timestamp":at, "type":"response_item",
            "payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":text}]}
        })
    };
    let before = turn("2026-01-01T09:59:00.000Z", "Before");
    let after = turn("2026-01-01T10:01:00.000Z", &"x".repeat(2 << 20));
    live.write(
        &format!(".codex/sessions/2026/01/01/rollout-2026-01-01T10-00-00-{native}.jsonl"),
        &format!("{before}\n{after}\n"),
    );
    let fork = live.json(&["chat", id, "--json"], &[]);
    assert_eq!(fork["data"]["messages"][0]["text"], "Before");
    assert_eq!(fork["data"]["more"], false);

    for agent in ["claude", "codex", "antigravity"] {
        live.session(id, json!({"view":"structured","agent":agent}));
        let file = format!(".mesa/default/sessions/journals/{id}.jsonl");
        let (delta, done) = if agent == "codex" {
            (
                json!({"method":"item/agentMessage/delta","params":{"itemId":"a","delta":"Lit"}}),
                json!({"method":"item/completed","params":{"item":{"type":"agentMessage","id":"a","text":"Lit."}}}),
            )
        } else {
            (
                json!({"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Lit"}}}),
                json!({"type":"assistant","message":{"content":[{"type":"text","text":"Lit."}]}}),
            )
        };
        let entry = |event| {
            format!(
                "{}\n",
                json!({"at":"2026-01-01T10:00:00.000Z","event":event})
            )
        };
        let first = entry(delta);
        live.write(&file, &first);
        let read = || {
            live.json(&["chat", id, "--count", "all", "--json"], &[])["data"]["messages"][0].clone()
        };
        let partial = read();
        assert_eq!(partial["streaming"], true, "{agent} {partial}");
        live.write(&file, &(first + &entry(done)));
        let settled = read();
        assert_eq!(settled["id"], partial["id"]);
        assert_eq!(settled["text"], "Lit.");
        assert!(settled.get("streaming").is_none());
    }
}
