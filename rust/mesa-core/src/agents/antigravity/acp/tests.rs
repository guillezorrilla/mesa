//! Antigravity's side of the protocol, told to `Acp` line by line.

use super::*;

/// A server's side: `acp` told `line`, what it says and sends.
fn told(acp: &mut Acp, line: Value) -> (Vec<Value>, Vec<Value>) {
    let said = acp.read(&line.to_string());
    assert!(!said.failed);
    (said.events, said.send)
}

fn options(model: &str, level: &str, mode: &str) -> Value {
    json!([
        {"id": "model", "currentValue": model, "options": [{"value": "gull", "name": "Gull"}]},
        {"id": "thought_level", "currentValue": level, "options": [{"value": "low", "name": "Low"}]},
        {"id": "mode", "currentValue": mode},
    ])
}

/// An open session, its first message sent, and that turn's request id.
fn opened(start: Start) -> (Acp, Vec<Value>, Value) {
    let mut acp = Acp::new(start);
    let first = acp.open();
    assert!(acp.send("Count the boats", &[]).is_empty());
    let (_, new) = told(&mut acp, json!({"id": first["id"], "result": {}}));
    let result = json!({"sessionId": "s1", "configOptions": options("gull", "high", "default")});
    let (events, mut send) = told(&mut acp, json!({"id": new[0]["id"], "result": result}));
    assert_eq!(events[0]["session_id"], "s1");
    assert_eq!(events[1]["response"]["response"]["effort"], "high");
    let mut sent = new;
    // One at a time: agy answers side by side, and two at once undo each other.
    while send[0]["method"] == "session/set_config_option" {
        assert_eq!(send.len(), 1);
        let id = send[0]["id"].clone();
        sent.append(&mut send);
        send = told(&mut acp, json!({"id": id, "result": {}})).1;
    }
    let turn = send[0]["id"].clone();
    sent.append(&mut send);
    (acp, sent, turn)
}

fn update(kind: &str, more: Value) -> Value {
    let mut update = more;
    update["sessionUpdate"] = json!(kind);
    json!({"method": "session/update", "params": {"sessionId": "s1", "update": update}})
}

#[test]
fn a_resumed_session_gets_its_settings_before_its_first_message() {
    let (_, sent, _) = opened(Start {
        resume: Some("s1".into()),
        model: Some("gull-low".into()),
        mode: Some("auto".into()),
        ..Start::default()
    });
    let did: Vec<_> = sent
        .iter()
        .map(|m| (m["method"].as_str().unwrap(), &m["params"]["value"]))
        .collect();
    let set = "session/set_config_option";
    let expected = [
        ("session/resume", &Value::Null),
        (set, &json!("gull")),
        (set, &json!("low")),
        (set, &json!("auto")),
        ("session/prompt", &Value::Null),
    ];
    assert_eq!(did, expected);
}

#[test]
fn a_turn_reads_as_claude_codes() {
    let (mut acp, _, turn) = opened(Start::default());
    let chunk = |text: &str| json!({"content": {"type": "text", "text": text}});
    let (thinking, _) = told(&mut acp, update("agent_thought_chunk", chunk("Hm")));
    assert_eq!(thinking[0]["event"]["delta"]["thinking"], "Hm");
    let (plan, _) = told(
        &mut acp,
        update(
            "plan",
            json!({"entries":[{"content":"Check wick","status":"pending"}]}),
        ),
    );
    assert_eq!(plan[0]["entries"][0]["content"], "Check wick");
    let (spoke, _) = told(&mut acp, update("agent_message_chunk", chunk("Look")));
    assert_eq!(spoke[0]["message"]["content"][0]["thinking"], "Hm");
    assert_eq!(spoke[1]["event"]["delta"]["text"], "Look");
    told(&mut acp, update("agent_message_chunk", chunk("ing")));
    let call = json!({"toolCallId": "t1", "name": "run_command", "status": "in_progress",
        "rawInput": {"CommandLine": "ls"}});
    let (ran, _) = told(&mut acp, update("tool_call", call));
    assert_eq!(ran[0]["message"]["content"][0]["text"], "Looking");
    assert_eq!(ran[1]["message"]["content"][0]["name"], "Bash");
    let done = json!({"toolCallId": "t1", "status": "completed",
        "rawOutput": {"output": "no", "exit_code": 1}});
    let (done, _) = told(&mut acp, update("tool_call_update", done));
    let result = &done[0]["message"]["content"][0];
    assert_eq!(
        (done.len(), &result["is_error"], &result["content"]),
        (1, &json!(true), &json!("no"))
    );
    // A second message waits for the turn's end.
    assert!(acp.send("And the oars", &[]).is_empty());
    let (end, next) = told(
        &mut acp,
        json!({"id": turn, "result": {"stopReason": "end_turn"}}),
    );
    assert_eq!(end[0]["subtype"], "success");
    assert_eq!(next[0]["params"]["prompt"][0]["text"], "And the oars");
}

#[test]
fn a_permission_is_answered_once_and_cancelled_with_its_turn() {
    let (mut acp, _, _) = opened(Start::default());
    let ask = json!({"id": "1", "method": "session/request_permission", "params": {
        "toolCall": {"toolCallId": "t1", "name": "write_file",
            "rawInput": {"Path": "/w/a", "Content": "x"}},
        "options": [{"optionId": "yes", "kind": "allow_once"}, {"optionId": "no", "kind": "reject_once"}]}});
    let (events, _) = told(&mut acp, ask.clone());
    let asked = events.last().unwrap();
    assert_eq!(asked["request_id"], "t1:1");
    assert_eq!(asked["request"]["input"]["file_path"], "/w/a");
    assert!(asked["request"].get("permission_suggestions").is_none());
    let answer = acp.deny("t1:1");
    assert_eq!(answer[0]["id"], "1");
    assert_eq!(answer[0]["result"]["outcome"]["optionId"], "no");
    assert!(acp.allow("t1:1", &Value::Null, false).is_empty());
    told(&mut acp, ask);
    let stop = acp.interrupt();
    assert_eq!(stop[0]["method"], "session/cancel");
    assert_eq!(stop[1]["result"]["outcome"]["outcome"], "cancelled");
    // One it asks before it hears of the cancel.
    let late = json!({"id": "2", "method": "session/request_permission", "params": {
        "toolCall": {"toolCallId": "t2", "name": "run_command", "rawInput": {"CommandLine": "ls"}},
        "options": [{"optionId": "yes", "kind": "allow_once"}]}});
    let (events, send) = told(&mut acp, late);
    assert_eq!(send[0]["result"]["outcome"]["outcome"], "cancelled");
    assert_eq!(events.last().unwrap()["type"], "assistant");
}

#[test]
fn a_turn_interrupted_before_the_session_opens_ends() {
    let mut acp = Acp::new(Start::default());
    let first = acp.open();
    acp.send("Count the boats", &[]);
    assert!(acp.interrupt().is_empty());
    let (_, new) = told(&mut acp, json!({"id": first["id"], "result": {}}));
    let result = json!({"sessionId": "s1"});
    let (events, send) = told(&mut acp, json!({"id": new[0]["id"], "result": result}));
    assert!(send.is_empty());
    assert_eq!(events.last().unwrap()["subtype"], "cancelled");
    assert_eq!(acp.send("And the oars", &[])[0]["method"], "session/prompt");
}

#[test]
fn a_turn_interrupted_while_a_setting_is_asked_for_ends() {
    let (mut acp, _, turn) = opened(Start::default());
    told(
        &mut acp,
        json!({"id": turn, "result": {"stopReason": "end_turn"}}),
    );
    let set = acp.set(None, Some("low"), None);
    assert!(acp.send("Count the boats", &[]).is_empty());
    assert!(acp.interrupt().is_empty());
    let result = json!({"configOptions": options("gull", "low", "default")});
    let (events, send) = told(&mut acp, json!({"id": set[0]["id"], "result": result}));
    assert!(send.is_empty());
    assert_eq!(events.last().unwrap()["subtype"], "cancelled");
    assert_eq!(acp.send("And the oars", &[])[0]["method"], "session/prompt");
}

#[test]
fn a_command_it_may_run_unasked_asks_no_one() {
    let (mut acp, _, _) = opened(Start {
        cwd: "/w".into(),
        unasked: Unasked {
            commands: vec!["mesa report"],
            exact: Vec::new(),
        },
        ..Start::default()
    });
    let ask_in = |folder: &str, command: &str| {
        json!({"id": 4, "method": "session/request_permission", "params": {
        "toolCall": {"toolCallId": format!("{folder}{command}"), "name": "run_command",
            "rawInput": {"CommandLine": command, "Cwd": folder}},
        "options": [{"optionId": "yes", "kind": "allow_once"}]}})
    };
    let ask = |command: &str| ask_in("/w", command);
    let elsewhere = told(&mut acp, ask_in("/x", "mesa report done Counted"));
    assert!(elsewhere.1.is_empty());
    let (events, send) = told(&mut acp, ask("mesa report done Counted"));
    assert_eq!(send[0]["result"]["outcome"]["optionId"], "yes");
    assert_eq!(events.last().unwrap()["type"], "assistant");
    let (events, send) = told(&mut acp, ask("mesa report done Counted; rm x"));
    assert!(send.is_empty() && events.last().unwrap()["type"] == "control_request");
}

#[test]
fn what_it_refuses_is_said() {
    let (mut acp, _, _) = opened(Start::default());
    let set = acp.set(Some("tern"), None, None);
    let error = json!({"message": "Invalid params", "data": "no model tern"});
    let (events, _) = told(&mut acp, json!({"id": set[0]["id"], "error": error}));
    assert_eq!(
        events[0]["response"]["error"],
        "Invalid params: no model tern"
    );
    let mut acp = Acp::new(Start::default());
    let first = acp.open();
    let said =
        acp.read(&json!({"id": first["id"], "error": {"message": "Sign in first"}}).to_string());
    assert!(said.failed && said.events[0].to_string().contains("Sign in first"));
    let mut old = Acp::new(Start::default());
    old.open();
    assert!(old.ended()[0].to_string().contains("CLI 1.6 or later"));
}

/// A question as agy 1.6.4 asks it, about `properties`.
fn asks(properties: Value) -> Value {
    json!({"id": "7", "method": "elicitation/create", "params": {"toolCallId": "q", "mode": "form",
        "requestedSchema": {"type": "object", "properties": properties}}})
}

fn boats() -> Value {
    json!({
        "q1": {"type": "string", "title": "Which boat?",
            "oneOf": [{"const": "1", "title": "Gull"}, {"const": "2", "title": "Heron"}]},
        "q1_other": {"type": "string", "title": "Other"},
        "q2": {"type": "array", "title": "Which colours?", "items": {"anyOf": [
            {"const": "1", "title": "Red"}, {"const": "2", "title": "Red, dark"}, {"const": "3", "title": "Blue"}]}},
        "q2_other": {"type": "string", "title": "Other"},
    })
}

fn asking() -> Acp {
    let (mut acp, _, _) = opened(Start::default());
    let call = json!({"toolCallId": "q", "name": "ask_question", "status": "in_progress",
        "rawInput": {"questions": [{"question": "Which boat?", "options": ["Gull", "Heron"]}]}});
    let (events, _) = told(&mut acp, update("tool_call", call));
    let step = &events[0]["message"]["content"][0];
    assert_eq!(step["name"], "AskUserQuestion");
    assert_eq!(
        step["input"]["questions"][0]["options"][1]["label"],
        "Heron"
    );
    acp
}

/// What the journal says of the question's call once agy ends it, as it does whatever the answer.
fn ended(acp: &mut Acp) -> Vec<Value> {
    let done = json!({"toolCallId": "q", "name": "ask_question", "status": "completed"});
    told(acp, update("tool_call_update", done)).0
}

#[test]
fn each_question_is_answered_and_the_form_goes_back_once() {
    let mut acp = asking();
    let (events, send) = told(&mut acp, asks(boats()));
    assert!(send.is_empty());
    // The newest request is the one Mesa shows, so the first question is last.
    let ids: Vec<_> = events.iter().map(|e| e["request_id"].clone()).collect();
    assert_eq!(ids, ["q:7:1", "q:7:0"]);
    let second = &events[0]["request"]["input"]["questions"][0];
    assert_eq!(
        (&second["question"], &second["multiSelect"]),
        (&json!("Which colours?"), &json!(true))
    );
    let first = json!({"answers": {"Which boat?": "The old one"}});
    assert!(acp.allow("q:7:0", &first, false).is_empty());
    let second = json!({"answers": {"Which colours?": "Red, dark, Blue"}});
    let sent = acp.allow("q:7:1", &second, false);
    assert_eq!(sent[0]["id"], "7");
    let content = json!({"q1_other": "The old one", "q2": ["2", "3"]});
    assert_eq!(
        sent[0]["result"],
        json!({"action": "accept", "content": content})
    );
    let result = &ended(&mut acp)[0]["message"]["content"][0];
    assert_eq!(result["is_error"], false);
    assert_eq!(
        result["content"],
        "Which boat?: The old one\nWhich colours?: Red, dark, Blue"
    );
}

#[test]
fn a_question_refused_or_not_shown_is_declined_and_its_call_fails() {
    let mut acp = asking();
    told(&mut acp, asks(boats()));
    assert_eq!(acp.deny("q:7:0")[0]["result"]["action"], "decline");
    let events = ended(&mut acp);
    // The other question of the form waits for nothing now.
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "control_cancel_request" && e["request_id"] == "q:7:1")
    );
    assert_eq!(
        events.last().unwrap()["message"]["content"][0]["is_error"],
        true
    );
    let mut acp = asking();
    let (events, send) = told(
        &mut acp,
        asks(json!({"depth": {"type": "number", "title": "How deep?"}})),
    );
    assert!(events.is_empty());
    assert_eq!(send[0]["result"]["action"], "decline");
    let mut acp = asking();
    told(&mut acp, asks(boats()));
    assert_eq!(acp.interrupt()[1]["result"]["action"], "cancel");
}

#[test]
fn allow_always_is_offered_and_sent_only_when_the_request_has_it() {
    let (mut acp, _, _) = opened(Start::default());
    let ask = json!({"id": 3, "method": "session/request_permission", "params": {
        "toolCall": {"toolCallId": "t", "name": "run_command", "rawInput": {"CommandLine": "ls"}},
        "options": [{"optionId": "once", "kind": "allow_once"}, {"optionId": "ever", "kind": "allow_always"},
            {"optionId": "no", "kind": "reject_once"}]}});
    for (always, option) in [(true, "ever"), (false, "once")] {
        let (events, _) = told(&mut acp, ask.clone());
        let offered = &events.last().unwrap()["request"]["permission_suggestions"];
        assert_eq!(offered.as_array().unwrap().len(), 1);
        let sent = acp.allow("t:3", &Value::Null, always);
        assert_eq!(sent[0]["result"]["outcome"]["optionId"], option);
    }
}

#[test]
fn a_call_its_turn_leaves_open_ends_with_it() {
    let (mut acp, _, turn) = opened(Start::default());
    let call = json!({"toolCallId": "t", "name": "run_command", "status": "pending",
        "rawInput": {"CommandLine": "ls"}});
    told(&mut acp, update("tool_call", call));
    let (events, _) = told(
        &mut acp,
        json!({"id": turn, "result": {"stopReason": "cancelled"}}),
    );
    let result = &events[0]["message"]["content"][0];
    assert_eq!(
        (&result["tool_use_id"], &result["is_error"]),
        (&json!("t"), &json!(true))
    );
    assert_eq!(events[1]["type"], "result");
}

#[test]
fn its_commands_are_said_once_as_claude_codes() {
    let (mut acp, _, _) = opened(Start::default());
    let commands =
        json!({"availableCommands": [{"name": "goal", "description": "Run"}, {"name": "compact"}]});
    let (events, _) = told(
        &mut acp,
        update("available_commands_update", commands.clone()),
    );
    assert_eq!(events[0]["subtype"], "init");
    assert_eq!(events[0]["slash_commands"], json!(["goal", "compact"]));
    assert_eq!(
        events[0]["availableCommands"],
        commands["availableCommands"]
    );
    assert!(
        told(&mut acp, update("available_commands_update", commands))
            .0
            .is_empty()
    );
}

#[test]
fn an_image_goes_before_the_words() {
    let (mut acp, _, turn) = opened(Start::default());
    told(
        &mut acp,
        json!({"id": turn, "result": {"stopReason": "end_turn"}}),
    );
    let dir = std::env::temp_dir().join(format!("mesa-acp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let image = dir.join("tide.png");
    std::fs::write(&image, [137, 80, 78, 71, 13, 10, 26, 10]).unwrap();
    let paths = [image.display().to_string(), "/nowhere/oar.png".to_owned()];
    let sent = acp.send("What is it?", &paths);
    std::fs::remove_dir_all(&dir).unwrap();
    let prompt = &sent[0]["params"]["prompt"];
    assert_eq!(
        prompt[0],
        json!({"type": "image", "mimeType": "image/png", "data": "iVBORw0KGgo="})
    );
    let words = prompt[1]["text"].as_str().unwrap();
    assert!(
        words.starts_with("What is it?") && words.contains("/nowhere/oar.png is not attached"),
        "{words}"
    );
}

#[test]
fn a_fork_opens_a_conversation_of_its_own() {
    let mut acp = Acp::new(Start {
        resume: Some("s0".into()),
        fork: true,
        ..Start::default()
    });
    let first = acp.open();
    let (_, fork) = told(&mut acp, json!({"id": first["id"], "result": {}}));
    assert_eq!(fork[0]["method"], "session/fork");
    assert_eq!(fork[0]["params"]["sessionId"], "s0");
    let (events, _) = told(
        &mut acp,
        json!({"id": fork[0]["id"], "result": {"sessionId": "s1"}}),
    );
    assert_eq!(events[0]["session_id"], "s1");
}

#[test]
fn a_change_waits_for_the_one_before_it_whether_or_not_that_was_taken() {
    let (mut acp, _, _) = opened(Start::default());
    let model = acp.set(Some("tern"), Some("low"), None);
    assert_eq!(
        (model.len(), &model[0]["params"]["value"]),
        (1, &json!("tern"))
    );
    assert!(acp.set(None, None, Some("plan")).is_empty());
    let refused = json!({"id": model[0]["id"], "error": {"message": "no"}});
    let (_, level) = told(&mut acp, refused);
    assert_eq!(
        (level.len(), &level[0]["params"]["value"]),
        (1, &json!("low"))
    );
    let (_, mode) = told(&mut acp, json!({"id": level[0]["id"], "result": {}}));
    assert_eq!(mode[0]["params"]["value"], "plan");
}

#[test]
fn the_levels_are_the_running_models() {
    let (mut acp, _, _) = opened(Start::default());
    let levels = |model: &str, options: Value| {
        json!([{"id": "model", "currentValue": model, "options": [{"value": "gull"}, {"value": "tern"}]},
            {"id": "thought_level", "currentValue": "deep", "options": options}])
    };
    let set = acp.set(Some("tern"), None, None);
    let tern = levels("tern", json!([{"value": "deep"}]));
    let answer = json!({"id": set[0]["id"], "result": {"configOptions": tern}});
    let now = &told(&mut acp, answer).0[0]["response"]["response"];
    assert_eq!(
        (&now["model"], &now["effort"]),
        (&json!("tern"), &json!("deep"))
    );
    assert_eq!(now["efforts"], json!([{"value": "deep"}]));
    // The same again is no news; another list alone is.
    let same = json!({"configOptions": tern});
    assert!(
        told(&mut acp, update("config_option_update", same))
            .0
            .is_empty()
    );
    let more = levels("tern", json!([{"value": "deep"}, {"value": "low"}]));
    let (events, _) = told(
        &mut acp,
        update("config_option_update", json!({"configOptions": more})),
    );
    assert_eq!(
        events[0]["response"]["response"]["efforts"][1]["value"],
        "low"
    );
    // A model with no levels.
    let none = json!([{"id": "model", "currentValue": "gull", "options": [{"value": "gull"}]}]);
    let (events, _) = told(
        &mut acp,
        update("config_option_update", json!({"configOptions": none})),
    );
    let now = &events[0]["response"]["response"];
    assert_eq!(
        (&now["effort"], &now["efforts"]),
        (&Value::Null, &json!([]))
    );
}
