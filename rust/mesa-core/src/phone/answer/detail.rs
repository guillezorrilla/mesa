//! packages/core/src/phone/serve/answer.ts's session screen (`session`, `step`), over replies.ts
//! `phoneReplies`, `phoneChatReplies` and `replySegments`, and steps.ts `phoneSteps` and
//! `stepText`: a session's row, goal, newest replies cut into prose and code, the steps among
//! them, its output tail and queued replies. Replies come from `mesa review responses`, a
//! Structured session's from `mesa chat` (liveChat), the tail from `mesa logs --tail`.

mod budget;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::phone::answer::command;
use crate::phone::serve::rows::Kept;

/// rpc.ts SESSION_REPLIES.first: the replies an older phone, which names no count, gets.
const FIRST_REPLIES: u64 = 5;
/// How many output lines the session screen gets.
const TAIL: u32 = 60;
/// steps.ts MAX_STEPS and a row's one line.
const MAX_STEPS: usize = 60;
const LINE: usize = 160;

/// The steps and replies `responses` reads (sessionResponses), none for a plain terminal.
fn responses(call: &Call, row: &Value, id: &str) -> Result<Value, String> {
    if row["agent"] == "terminal" {
        return Ok(json!({"rows": [], "prompts": [], "steps": []}));
    }
    command(call, &["review", "responses"], &[id])
}

/// answer.ts `session`: the session screen's detail, `replies` newest replies (a phone that
/// names a count gets prompts, steps and the step it is on too).
/// watches.ts `readWatched`: its detail, and a plain terminal's output lines unless the watch
/// takes its stream; `None` when it cannot be read now.
pub fn watched(
    call: &Call,
    kept: &Kept,
    id: &str,
    replies: Option<u64>,
    stream: bool,
) -> Option<Value> {
    let detail = session(call, kept, id, replies).ok()?;
    if detail["row"]["terminal"] != true || stream {
        return Some(json!({"id": id, "detail": detail}));
    }
    let output = output(call, id).ok()?;
    Some(json!({"id": id, "detail": detail, "output": output["lines"]}))
}

/// mesa.ts `chatFile`: a structured session's journal, or its agent's transcript; none for a
/// session gone from the store or one with no agent conversation.
pub fn chat_file(call: &Call, id: &str) -> Option<std::path::PathBuf> {
    let dir = crate::profile::context::path(call, "sessions")?;
    let record = Value::Object(crate::sessions::record::store::get(
        std::path::Path::new(&dir),
        id,
    )?);
    if record["view"] == "structured" {
        return Some(crate::sessions::host::session::journal_file(call, id));
    }
    let agent = record["agent"].as_str()?;
    if record["kind"] != "interactive" || agent == "terminal" {
        return None;
    }
    crate::usage::readers::transcript(agent, record["agentSessionId"].as_str()?)?
}

pub fn session(call: &Call, kept: &Kept, id: &str, replies: Option<u64>) -> Result<Value, String> {
    let row = crate::phone::answer::managed_row(call, kept, id)?;
    session_for_row(call, &row, id, replies)
}

pub(super) fn output(call: &Call, id: &str) -> Result<Value, String> {
    Ok(json!({"lines": log_lines(call, id, 120)?}))
}

fn log_lines(call: &Call, id: &str, count: u32) -> Result<Value, String> {
    let mut log = command(call, &["logs", &format!("--tail={count}")], &[id])?;
    Ok(budget::lines(log["lines"].take()))
}

pub(crate) fn session_for_row(
    call: &Call,
    row: &Value,
    id: &str,
    replies: Option<u64>,
) -> Result<Value, String> {
    let count = replies.unwrap_or(FIRST_REPLIES) as usize;
    let structured = row["view"] == "structured";
    let read = if structured {
        command(call, &["chat", &format!("--count={count}")], &[id])?
    } else {
        responses(call, row, id)?
    };
    let mut detail = session_response(row, read, count, replies.is_some());
    // Phones that name a reply count read output separately. A single "line" in a
    // terminal redrawing in place can be the entire log, even for a short chat.
    detail["tail"] = if structured || replies.is_some() {
        json!([])
    } else {
        log_lines(call, id, TAIL)?
    };
    detail["queued"] = json!(queued(call, id)?);
    Ok(budget::detail(detail))
}

fn session_response(row: &Value, mut read: Value, count: usize, newer: bool) -> Value {
    let structured = row["view"] == "structured";
    let (replies, more) = if structured {
        let mut messages = match read["messages"].take() {
            Value::Array(messages) => messages,
            _ => Vec::new(),
        };
        messages.reverse();
        if newer {
            // Commands start their own turns and count toward step placement like prompts.
            for message in &mut messages {
                if message["from"] == "command" {
                    message["from"] = json!("you");
                }
            }
            let steps = super::chat::work(&messages, MAX_STEPS);
            // As in native::responses, only the last step can be current, until someone speaks.
            if messages.first().is_some_and(|m| m["from"] == "steps")
                && let Some(active) = steps.first()
                && (active["status"] == "running" || active["type"] == "thought")
            {
                read["current"] = active["id"].clone();
            }
            read["steps"] = Value::Array(steps);
        }
        messages.retain(|m| newer || m["from"] != "you");
        (to_replies(&messages), read["more"] == true)
    } else {
        let (messages, more) = chat_messages(&read, count, newer);
        (to_replies(&messages), more)
    };
    let mut detail = json!({
        "row": crate::phone::serve::rows::to_phone_row(row),
        "goal": row.get("goal").cloned().unwrap_or(Value::Null),
        "replies": replies,
        "more": more,
    });
    if row["agent"] != "terminal" {
        detail["chatSearch"] = json!(true);
    }
    if super::interactive_agent(row) {
        detail["photos"] = json!(true);
    }
    if let Some(capability) = super::settings::capability(row) {
        detail[capability] = json!(true);
    }
    if newer {
        detail["steps"] = if structured {
            read["steps"].take()
        } else {
            json!(phone_steps(&read["steps"], count))
        };
        if crate::shared::formats::js_json::truthy(&read["current"]) {
            detail["current"] = read["current"].clone();
        }
    }
    detail["archived"] = json!(crate::shared::formats::js_json::truthy(&row["archivedAt"]));
    detail
}

/// answer.ts `step`: one step's whole text, as its opened row shows it.
pub fn step(call: &Call, kept: &Kept, id: &str, step: &str) -> Result<Value, String> {
    let row = crate::phone::answer::managed_row(call, kept, id)?;
    if row["view"] == "structured" {
        let chat = command(call, &["chat", "--count=20"], &[id])?;
        if let Some(result) = super::chat::opened(&chat["messages"], step) {
            return Ok(budget::opened_step(result));
        }
    }
    let read = responses(call, &row, id)?;
    let found = read["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|s| s["id"] == step)
        .ok_or_else(|| format!("no step {step} in session {id}"))?;
    let text = match found["type"].as_str() {
        Some("tool") => found["output"].as_str().unwrap_or_default().to_owned(),
        Some("edit") => found["hunk"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => found["text"].as_str().unwrap_or_default().to_owned(),
    };
    let text =
        crate::agents::reading::turns::keep(&text).ok_or("this step's text does not read")?;
    Ok(json!({"text": text}))
}

/// queue.ts `of`: session `id`'s queued replies, oldest first, as the phone shows them.
pub fn queued(call: &Call, id: &str) -> Result<Vec<Value>, String> {
    let held = crate::sessions::input::queue::listed(call)?;
    Ok(held
        .into_iter()
        .filter(|m| m["session"] == id)
        .map(|mut m| {
            if let Some(m) = m.as_object_mut() {
                m.remove("session");
                m.remove("from");
            }
            m
        })
        .collect())
}

/// chat.ts `chatMessages` over replies, prompts and commands: the newest `count` replies, newest
/// first, the person's prompts among them when `with_prompts`, and whether older ones exist.
fn chat_messages(read: &Value, count: usize, with_prompts: bool) -> (Vec<Value>, bool) {
    let message = |m: &Value, from: &str| {
        json!({"id": m["revision"], "at": m.get("at").cloned().unwrap_or(Value::Null),
            "text": m.get("command").unwrap_or(&m["text"]), "from": from, "output": m["output"]})
    };
    let prompts_before = |newer: usize| -> Vec<Value> {
        if !with_prompts {
            return Vec::new();
        }
        let mut said: Vec<&Value> = ["prompts", "commands"]
            .into_iter()
            .flat_map(|field| read[field].as_array().into_iter().flatten())
            .filter(|p| p["newer"].as_u64() == Some(newer as u64))
            .collect();
        said.sort_by_key(|m| m["newerMessages"].as_u64());
        said.into_iter().map(|p| message(p, "you")).collect()
    };
    let rows = read["rows"].as_array().cloned().unwrap_or_default();
    let mut messages = prompts_before(0);
    for (index, row) in rows.iter().take(count).enumerate() {
        messages.push(message(row, "agent"));
        messages.extend(prompts_before(index + 1));
    }
    (messages, rows.len() > count)
}

/// Keep the original revision for quotes. Only a trailing prose block is Codex metadata.
pub(super) fn visible_text(message: &Value) -> &str {
    let text = message["text"].as_str().unwrap_or_default();
    if message["from"] != "agent" {
        return text;
    }
    let Some((body, tail)) = text.rsplit_once("<oai-mem-citation>") else {
        return text;
    };
    let close = "</oai-mem-citation>";
    if (!body.is_empty() && !body.ends_with('\n'))
        || !tail.trim_start().starts_with("<citation_entries>")
        || !(tail.trim_end().ends_with(close)
            || (message["streaming"] == true && !tail.contains(close)))
        || reply_segments(text)
            .last()
            .is_none_or(|s| s["code"] == true)
    {
        return text;
    }
    body.trim_end()
}

/// replies.ts `toReplies`: chat items as the phone's replies, steps and commands left out.
fn to_replies(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .filter(|m| m["from"] != "steps" && m["from"] != "command")
        .map(|m| {
            let text = visible_text(m);
            let segments = if m["from"] == "you" {
                vec![json!({"code": false, "text": text})]
            } else {
                reply_segments(text)
            };
            let mut reply =
                json!({"id": m["id"], "at": m["at"], "from": m["from"], "segments": segments});
            if m["from"] == "you"
                && let Some(output) = m["output"].as_str().filter(|s| !s.trim().is_empty())
            {
                reply["commandOutput"] = json!(crate::vault::map::clip(output, 600));
            }
            if let Some(send_id) = m["sendId"].as_str() {
                reply["sendId"] = json!(send_id);
            }
            for key in ["footer", "streaming"] {
                if let Some(value) = m.get(key) {
                    reply[key] = value.clone();
                }
            }
            reply
        })
        .collect()
}

/// replies.ts `replySegments`: a reply cut into prose and fenced code, in order; a code
/// segment holds the block without its fences, an unclosed block runs to the end.
pub fn reply_segments(text: &str) -> Vec<Value> {
    let mut segments = Vec::new();
    let mut open: Option<String> = None;
    let mut lines: Vec<&str> = Vec::new();
    let flush = |lines: &mut Vec<&str>, code: bool, segments: &mut Vec<Value>| {
        let body = lines.join("\n");
        let trimmed = crate::shared::formats::schema::js_trim(&body);
        if !trimmed.is_empty() {
            let text = if code { body.as_str() } else { trimmed };
            segments.push(json!({"code": code, "text": text}));
        }
        lines.clear();
    };
    for line in text.split('\n') {
        match &open {
            Some(marker) if crate::sessions::native::responses::closes_fence(line, marker) => {
                flush(&mut lines, true, &mut segments);
                open = None;
            }
            None if crate::sessions::native::responses::opens_fence(line).is_some() => {
                flush(&mut lines, false, &mut segments);
                open =
                    crate::sessions::native::responses::opens_fence(line).map(|(marker, _)| marker);
            }
            _ => lines.push(line),
        }
    }
    flush(&mut lines, open.is_some(), &mut segments);
    segments
}

/// steps.ts `phoneSteps`: the steps among the `count` newest replies, each cut to its row.
fn phone_steps(steps: &Value, count: usize) -> Vec<Value> {
    steps
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["newer"].as_u64().is_some_and(|n| n as usize <= count))
        .take(MAX_STEPS)
        .map(|s| {
            let text = |k: &str| s[k].as_str().unwrap_or_default();
            let mut row = match s["type"].as_str() {
                Some("thought") => json!({"type": "thought", "id": s["id"], "newer": s["newer"],
                    "line": crate::vault::map::clip(&crate::agents::reading::turns::first_line_of(text("text")), LINE)}),
                Some("edit") => json!({"type": "edit", "id": s["id"], "newer": s["newer"],
                    "path": s["path"], "added": s["added"], "removed": s["removed"],
                    "status": s["status"]}),
                _ => json!({"type": "tool", "id": s["id"], "newer": s["newer"], "kind": s["kind"],
                    "name": s["name"], "target": crate::vault::map::clip(text("target"), LINE),
                    "status": s["status"]}),
            };
            row["newerMessages"] = s["newerMessages"].clone();
            row
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) const JOURNAL: [&str; 7] = [
        r#"{"sent":{"type":"user","text":"Start"}}"#,
        r#"{"event":{"type":"assistant","message":{"content":[{"type":"tool_use","id":"a","name":"Bash","input":{"command":"ls"}}]}}}"#,
        r#"{"sent":{"type":"user","text":"Check too","sendId":"photo1"}}"#,
        r#"{"event":{"type":"assistant","message":{"content":[{"type":"tool_use","id":"b","name":"Bash","input":{"command":"pwd"}}]}}}"#,
        r#"{"event":{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"b","content":"garden"}]}}}"#,
        r#"{"event":{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"Checking"}]}}}"#,
        r#"{"event":{"type":"assistant","message":{"content":[{"type":"text","text":"Done"}]}}}"#,
    ];

    #[test]
    fn structured_session_keeps_runs_between_messages_and_only_the_latest_step_current() {
        let journal = JOURNAL;
        let response = |end, newer| {
            let (messages, _) = crate::sessions::host::live_chat::folded(
                &journal[..end],
                "/w",
                "claude",
                &Default::default(),
            )
            .unwrap();
            session_response(
                &json!({"view":"structured"}),
                json!({"messages":messages}),
                5,
                newer,
            )
        };
        assert_eq!(response(2, true)["current"], "a");
        assert!(response(3, true).get("current").is_none());
        assert_eq!(response(4, true)["current"], "b");
        let finished = response(5, true);
        assert_eq!(finished["steps"][1]["status"], "running");
        assert!(finished.get("current").is_none());
        let thinking = response(6, true);
        assert_eq!(thinking["steps"][0]["status"], "done");
        assert_eq!(thinking["current"], thinking["steps"][0]["id"]);

        let detail = response(journal.len(), true);
        assert!(detail.get("current").is_none());
        assert_eq!(detail["replies"][1]["sendId"], "photo1");
        assert_eq!(detail["replies"][1]["segments"][0]["text"], "Check too");
        let steps = detail["steps"].as_array().unwrap();
        assert!(steps.iter().all(|step| step["newer"] == 1));
        assert_eq!(steps[1]["id"], "b");
        assert_eq!(steps[1]["newerMessages"], 1);
        assert_eq!(steps[2]["id"], "a");
        assert_eq!(steps[2]["newerMessages"], 2);
        let commands = json!({"messages":[
            {"id":"a","from":"steps","steps":[{"id":"s","kind":"command","status":"done"}]},
            {"id":"b","from":"command","text":"/review","output":"Review ready"},
            {"id":"c","from":"agent","text":"Looks good"}
        ]});
        let row = json!({"view":"structured"});
        let turns = session_response(&row, commands.clone(), 5, true);
        assert_eq!(turns["replies"][1]["from"], "you");
        assert_eq!(turns["steps"][0]["newerMessages"], 2);
        assert_eq!(turns["replies"][1]["commandOutput"], "Review ready");
        assert_eq!(
            session_response(&row, commands, 5, false)["replies"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let old = response(journal.len(), false);
        assert_eq!(old["replies"].as_array().unwrap().len(), 1);
        assert!(old.get("steps").is_none());
    }

    #[test]
    fn segments_cut_prose_and_code() {
        let text = "Intro\n\n```rust\nfn main() {}\n```\n  after  \n~~~\nopen";
        assert_eq!(
            reply_segments(text),
            vec![
                json!({"code": false, "text": "Intro"}),
                json!({"code": true, "text": "fn main() {}"}),
                json!({"code": false, "text": "after"}),
                json!({"code": true, "text": "open"}),
            ]
        );
    }

    #[test]
    fn messages_place_prompts_among_replies() {
        let read = json!({
            "rows": [{"revision": "r2", "text": "two", "at": "2"}, {"revision": "r1", "text": "one"}],
            "prompts": [{"revision": "p1", "text": "go", "at": "1", "newer": 1, "newerMessages": 2}],
            "commands": [{"revision": "c1", "command": "/compact", "at": "1.5", "newer": 1, "newerMessages": 1}],
        });
        let (messages, more) = chat_messages(&read, 1, true);
        let ids: Vec<&str> = messages.iter().filter_map(|m| m["id"].as_str()).collect();
        assert_eq!(ids, ["r2", "c1", "p1"]);
        assert_eq!(messages[1]["from"], "you");
        assert_eq!(messages[1]["text"], "/compact");
        assert!(more);
        assert_eq!(chat_messages(&read, 5, false).0.len(), 2);
    }
}
