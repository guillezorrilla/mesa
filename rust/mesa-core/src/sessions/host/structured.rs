//! A Structured session's pending prompt (sessions/answer/structured.ts, ADR-0029): the request
//! its agent's runner sent (Claude's `can_use_tool`, AskUserQuestion included; Codex's approval
//! request), read from its journal, and answered through its host's socket, never its pane.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::agents::reading::prompt_readers::{asked_question, tool_summary};
use crate::cli::dispatch::Call;
use crate::sessions::window::tmux::Failed;

/// What a person denied from Mesa tells the agent when they typed no reason.
pub(super) const DENIED: &str = "The person denied this from Mesa.";

/// A request the agent waits on, whichever agent sent it.
pub struct Waiting {
    pub request_id: String,
    pub tool: String,
    input: Value,
    suggestions: Vec<Value>,
    about: Option<String>,
}

/// A parser's field, none when it is JS `undefined`.
fn defined(v: &Value) -> Option<&Value> {
    (!v.is_null() && !claude_stream_events::js::is_undefined(v)).then_some(v)
}

/// `waitingRequest`: the last request Mesa has not answered or interrupted, the agent has not
/// cancelled or resolved, and whose turn has not ended; `None` when a line does not read here.
fn waiting_request(lines: &[&str], agent: &str) -> Option<Option<Waiting>> {
    let mut pending: Vec<Waiting> = Vec::new();
    let set = |w: Waiting, pending: &mut Vec<Waiting>| match pending
        .iter_mut()
        .find(|p| p.request_id == w.request_id)
    {
        // A Map keeps a key's first place.
        Some(slot) => *slot = w,
        None => pending.push(w),
    };
    for line in lines {
        let Some(entry) = crate::shared::formats::js_json::parse_lossy(line) else {
            continue;
        };
        // `entry.at` of a null line throws in the original.
        if entry.is_null() {
            return None;
        }
        let sent = &entry["sent"];
        if crate::shared::formats::js_json::truthy(sent) {
            match sent["type"].as_str() {
                Some("interrupt" | "stop") => pending.clear(),
                Some("allow" | "deny") => {
                    let id = crate::sessions::host::client::js_string(&sent["requestId"]);
                    pending.retain(|p| p.request_id != id);
                }
                _ => {}
            }
            continue;
        }
        let Some(event) = entry.get("event") else {
            continue;
        };
        let text = crate::shared::formats::js_json::compact(event);
        if agent == "codex" {
            let e = codex_appserver_events::port::parse_app_server_line(text).ok()?;
            match e["type"].as_str() {
                Some("approval") => {
                    let tool = if e["kind"] == "command" {
                        "Command"
                    } else {
                        "File change"
                    };
                    let about = defined(&e["command"]).or(defined(&e["reason"]));
                    let about = about.and_then(Value::as_str).filter(|a| !a.is_empty());
                    let w = Waiting {
                        request_id: e["requestId"].as_str()?.to_owned(),
                        tool: tool.into(),
                        input: json!({}),
                        suggestions: Vec::new(),
                        about: about.map(str::to_owned),
                    };
                    set(w, &mut pending);
                }
                Some("resolved") => {
                    let id = e["requestId"].as_str()?;
                    pending.retain(|p| p.request_id != id);
                }
                Some("turn_completed") => pending.clear(),
                _ => {}
            }
        } else {
            let e = claude_stream_events::port::parse_stream_line(text).ok()?;
            match e["type"].as_str() {
                Some("permission_request") => {
                    let w = Waiting {
                        request_id: e["requestId"].as_str()?.to_owned(),
                        tool: e["toolName"].as_str()?.to_owned(),
                        input: e["input"].clone(),
                        suggestions: e["suggestions"].as_array()?.clone(),
                        // Antigravity's, which its own card shows too.
                        about: (e["input"]["BypassSandbox"] == true).then(|| {
                            let tool = e["toolName"].as_str().unwrap_or_default();
                            format!(
                                "{} (outside its sandbox)",
                                tool_summary(tool, Some(&e["input"]))
                            )
                        }),
                    };
                    set(w, &mut pending);
                }
                Some("result") => pending.clear(),
                _ if event["type"] == "control_cancel_request" => {
                    let id = crate::sessions::host::client::js_string(&event["request_id"]);
                    pending.retain(|p| p.request_id != id);
                }
                _ => {}
            }
        }
    }
    Some(pending.pop())
}

/// `promptOf`: a question's answers by number, or a permission's Allow, Allow always (when
/// Claude suggests rules) and Deny, as PendingPrompt.
fn prompt_of(id: &str, w: &Waiting) -> Value {
    let mut p = Map::new();
    p.insert("status".into(), json!("pending"));
    p.insert("session".into(), json!(id));
    p.insert("id".into(), json!(w.request_id));
    p.insert("freeText".into(), json!(true));
    if w.tool == "AskUserQuestion" {
        let Some(asked) = asked_question(Some(&w.input)) else {
            let reason = format!(
                "Mesa answers one question of up to 8 answers; decline this one with mesa answer {id} --text \"<why>\""
            );
            return json!({"status": "unsupported", "session": id, "reason": reason});
        };
        let summary = if asked.multi {
            format!("{} (choose one or more: 1,3)", asked.text)
        } else {
            asked.text
        };
        p.insert("kind".into(), json!("question"));
        p.insert("tool".into(), json!(w.tool));
        p.insert("summary".into(), json!(summary));
        p.insert("options".into(), json!(asked.choices));
        return Value::Object(p);
    }
    let mut options = vec![json!({"id": "allow", "label": "Allow"})];
    if !w.suggestions.is_empty() {
        options.push(json!({"id": "always", "label": "Allow always"}));
    }
    options.push(json!({"id": "deny", "label": "Deny"}));
    let summary = w
        .about
        .clone()
        .unwrap_or_else(|| tool_summary(&w.tool, Some(&w.input)));
    p.insert("kind".into(), json!("permission"));
    p.insert("tool".into(), json!(w.tool));
    p.insert("summary".into(), json!(summary));
    if w.tool == "ExitPlanMode"
        && let Some(plan) = w.input["plan"].as_str()
    {
        p.insert("plan".into(), json!(plan));
    }
    p.insert("options".into(), json!(options));
    Value::Object(p)
}

/// `journalPrompt`: the prompt journal `lines` say session `id`'s agent waits on.
pub fn journal_prompt(lines: &[&str], id: &str, agent: &str) -> Option<Option<Value>> {
    Some(waiting_request(lines, agent)?.map(|w| prompt_of(id, &w)))
}

/// The host socket of session `id`.
fn socket(call: &Call, id: &str) -> Option<std::path::PathBuf> {
    Some(Path::new(&crate::profile::context::path_of(call, "hosts")).join(format!("{id}.sock")))
}

/// `structuredPrompt`: the request session `r` waits on and its prompt, while its host runs;
/// none when nothing waits or no host answers. `None` when unsure.
pub fn found(call: &Call, r: &Value) -> Option<Option<(Waiting, Value)>> {
    let id = r["id"].as_str()?;
    let text = crate::sessions::host::session::read_journal(
        &crate::sessions::host::session::journal_file(call, id),
    )?;
    let lines = crate::sessions::host::session::journal_lines(&text);
    let Some(waiting) = waiting_request(&lines, r["agent"].as_str()?)? else {
        return Some(None);
    };
    // The journal outlives the host: a request its process died with waits on nothing now.
    if crate::sessions::host::client::ask(&socket(call, id)?, r#"{"type":"ping"}"#).is_none() {
        return Some(None);
    }
    let prompt = prompt_of(id, &waiting);
    Some(Some((waiting, prompt)))
}

/// What `answerStructured` gave: the option chosen and the answer as a person reads it.
pub struct Answered {
    pub option: Option<String>,
    pub answer: String,
}

/// `hostAnswer` and `answerStructured`: the request that gives `option` or `text` as the
/// answer, sent to the host.
pub fn answer(
    call: &Call,
    id: &str,
    (waiting, prompt): &(Waiting, Value),
    option: Option<&str>,
    text: Option<&str>,
) -> Option<Result<Answered, Failed>> {
    let usage = |m: String| Some(Err(Failed::new("usage", m)));
    if option.is_none() && text.is_none() {
        return usage("pass an option or --text".into());
    }
    let request_id = waiting.request_id.as_str();
    let (ask, answered) = if prompt["status"] != "pending" {
        let (Some(text), None) = (text, option) else {
            return usage(prompt["reason"].as_str()?.to_owned());
        };
        let ask = json!({"type": "deny", "requestId": request_id, "message": text});
        (
            ask,
            Answered {
                option: None,
                answer: text.to_owned(),
            },
        )
    } else {
        let options = prompt["options"].as_array()?;
        let mut chosen = Vec::new();
        for one in option
            .unwrap_or_default()
            .split(',')
            .filter(|o| !o.is_empty())
        {
            let Some(found) = options.iter().find(|o| o["id"] == one) else {
                let ids: Vec<&str> = options.iter().filter_map(|o| o["id"].as_str()).collect();
                return usage(format!(
                    "no option {one} on this prompt; choose one of: {}",
                    ids.join(", ")
                ));
            };
            chosen.push(found);
        }
        let first = chosen.first();
        let label = |o: &Value| o["label"].as_str().unwrap_or_default().to_owned();
        if chosen.len() > 1 && prompt["kind"] == "permission" {
            return usage("choose one option".into());
        }
        if text.is_some() && first.is_some_and(|f| f["id"] != "deny") {
            return usage("pass an option or --text, not both; only deny takes a reason".into());
        }
        if prompt["kind"] == "question" {
            // Several answers to a multi-select question go back joined, as Claude reads them.
            let answer = match first {
                Some(_) => chosen
                    .iter()
                    .map(|o| label(o))
                    .collect::<Vec<_>>()
                    .join(", "),
                None => text.unwrap_or_default().to_owned(),
            };
            let asked = asked_question(Some(&waiting.input)).map_or(String::new(), |a| a.text);
            let mut input = waiting.input.as_object().cloned().unwrap_or_default();
            input.insert("answers".into(), json!({asked: answer}));
            let ask = json!({"type": "allow", "requestId": request_id, "input": input});
            let option = first.map(|_| {
                chosen
                    .iter()
                    .filter_map(|o| o["id"].as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            });
            (ask, Answered { option, answer })
        } else if first.is_none_or(|f| f["id"] == "deny") {
            let ask =
                json!({"type": "deny", "requestId": request_id, "message": text.unwrap_or(DENIED)});
            let answer = text
                .map(str::to_owned)
                .or(first.map(|f| label(f)))
                .unwrap_or_default();
            (
                ask,
                Answered {
                    option: first.map(|_| "deny".to_owned()),
                    answer,
                },
            )
        } else {
            let first = first?;
            let mut ask = json!({"type": "allow", "requestId": request_id, "input": waiting.input});
            if first["id"] == "always" {
                ask["permissions"] = json!(waiting.suggestions);
            }
            let option = first["id"].as_str().map(str::to_owned);
            (
                ask,
                Answered {
                    option,
                    answer: label(first),
                },
            )
        }
    };
    let reply = crate::sessions::host::client::ask(
        &socket(call, id)?,
        &crate::shared::formats::js_json::compact(&ask),
    );
    let Some(reply) = reply else {
        let message = format!("session {id}'s host does not answer");
        return Some(Err(Failed::new("agent_unavailable", message)));
    };
    if !crate::shared::formats::js_json::truthy(&reply["ok"]) {
        let message = format!(
            "session {id}'s host: {}",
            crate::sessions::host::client::js_string(&reply["error"])
        );
        return Some(Err(Failed::new("agent_unavailable", message)));
    }
    Some(Ok(answered))
}
