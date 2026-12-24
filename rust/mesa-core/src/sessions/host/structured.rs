//! A Structured session's pending prompt (sessions/answer/structured.ts, ADR-0029): the request
//! its agent's runner sent (Claude's `can_use_tool`, AskUserQuestion included; Codex's approval
//! request), read from its journal, and answered through its host's socket, never its pane.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::agents::codex::requests::{self, Asked as Request, Card};
use crate::agents::one_by_one::OneByOne;
use crate::agents::reading::prompt_readers::{Asked, asked_question, tool_summary};
use crate::cli::dispatch::Call;
use crate::sessions::window::tmux::Failed;

/// What a person denied from Mesa tells the agent when they typed no reason.
pub(super) const DENIED: &str = "The person denied this from Mesa.";

/// A request the agent waits on, whichever agent sent it.
pub struct Waiting {
    request_id: String,
    pub tool: String,
    input: Value,
    /// Its questions, one after another; a request with none, or one, as itself.
    asked: OneByOne,
    /// What "Allow always" gives back, empty when it is not offered, and what it remembers.
    suggestions: Vec<Value>,
    remembers: Option<String>,
    about: Option<String>,
    /// Codex's question that came in a message: its answer is the next one.
    in_message: bool,
    /// A question that takes one of its answers only, or can be declined.
    fixed: bool,
    declines: bool,
}

impl Waiting {
    /// Codex's request `request_id`, shown as `card`.
    fn codex(request_id: String, card: Card, in_message: bool) -> Waiting {
        let question = card.tool.is_none();
        let ids = match card.questions.len() {
            0 | 1 => vec![request_id.clone()],
            several => (0..several)
                .map(|at| format!("{request_id}:{at}"))
                .collect(),
        };
        Waiting {
            request_id,
            asked: OneByOne::new(ids),
            tool: card.tool.unwrap_or("AskUserQuestion").into(),
            input: match question {
                true => json!({"questions": card.questions}),
                false => json!({}),
            },
            suggestions: card.always.iter().map(|_| json!("always")).collect(),
            remembers: card.always,
            about: card.about,
            in_message,
            fixed: card.fixed,
            declines: card.declines,
        }
    }

    /// The question it asks now, by its place.
    fn at(&self) -> usize {
        self.asked.open().next().unwrap_or_default()
    }

    /// The id of what it asks now.
    pub fn id(&self) -> &str {
        &self.asked.ids()[self.at()]
    }

    /// What it asks now, of several questions the one.
    fn now(&self) -> Value {
        match self.asked.ids().len() {
            1 => self.input.clone(),
            _ => json!({"questions": [self.input["questions"][self.at()]]}),
        }
    }

    /// The journalled answer `sent` to one of its several questions.
    fn heard(&mut self, id: &str, sent: &Value) {
        let given = sent["input"]["answers"].as_object();
        let given = given.and_then(|a| a.values().next()?.as_str());
        if let (Some(at), Some(given)) = (self.asked.asks(id), given) {
            self.asked.answer(at, given.to_owned());
        }
    }

    /// What answers its question of now with `given`: the host keeps it in the journal until the last
    /// of several, which sends them all.
    fn reply(&self, given: &str) -> Value {
        let one = self.now();
        let text = |q: &Value| q["question"].as_str().unwrap_or_default().to_owned();
        let Some(all) = self.asked.clone().answer(self.at(), given.to_owned()) else {
            let mut input = one.clone();
            input["answers"] = json!({text(&one["questions"][0]): given});
            return json!({"type": "allow", "requestId": self.id(), "input": input});
        };
        let questions = self.input["questions"].as_array().into_iter().flatten();
        let answers = questions.map(text).zip(all);
        if self.in_message {
            let said: Vec<String> = match self.asked.ids().len() {
                1 => vec![given.to_owned()],
                _ => answers.map(|(q, a)| format!("{q}: {a}")).collect(),
            };
            return json!({"type": "send", "text": said.join("\n")});
        }
        let mut input = self.input.clone();
        input["answers"] = Value::Object(answers.map(|(q, a)| (q, json!(a))).collect());
        json!({"type": "allow", "requestId": self.request_id, "input": input})
    }
}

/// The one question `input` asks, one with no answers to choose from included.
fn asked(input: &Value) -> Option<Asked> {
    asked_question(Some(input)).or_else(|| match input["questions"].as_array()?.as_slice() {
        [one] if one["options"].as_array().is_some_and(Vec::is_empty) => Some(Asked {
            text: one["question"].as_str()?.to_owned(),
            multi: false,
            choices: Vec::new(),
        }),
        _ => None,
    })
}

/// The question of `input` in one line, with its answers.
fn listed(input: &Value) -> String {
    let q = &input["questions"][0];
    let options = q["options"].as_array().into_iter().flatten();
    let labels: Vec<&str> = options.filter_map(|o| o["label"].as_str()).collect();
    let text = q["question"].as_str().unwrap_or_default();
    format!("{text} ({})", labels.join(", "))
}

/// The questions Codex asked in a message of the journal `lines` that no one answered yet.
pub(super) fn asked_in_message(lines: &[&str]) -> Option<Value> {
    let waiting = waiting_request(lines, "codex")??;
    waiting.in_message.then_some(waiting.input)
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
                Some("user") => pending.retain(|p| !p.in_message),
                Some("allow" | "deny") => {
                    let id = crate::sessions::host::client::js_string(&sent["requestId"]);
                    pending.retain(|p| p.request_id != id);
                    pending.iter_mut().for_each(|p| p.heard(&id, sent));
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
            // A new process of it numbers its requests from 0 again; the last one's are gone with it.
            let answers = event["id"].as_str();
            if answers.is_some_and(|id| id.starts_with("initialize#")) {
                pending.retain(|p| p.in_message);
                continue;
            }
            if let Some(id) = requests::id(event) {
                if let Some(Request::Card(card)) = requests::read(event) {
                    set(Waiting::codex(id, card, false), &mut pending);
                }
                continue;
            }
            if let Some((id, card)) = requests::asked_in_message(event) {
                set(Waiting::codex(id, card, true), &mut pending);
                continue;
            }
            let e = codex_appserver_events::port::parse_app_server_line(text).ok()?;
            match e["type"].as_str() {
                Some("resolved") => {
                    let id = e["requestId"].as_str()?;
                    pending.retain(|p| p.request_id != id);
                }
                Some("turn_completed") => pending.retain(|p| p.in_message),
                _ => {}
            }
        } else {
            let e = claude_stream_events::port::parse_stream_line(text).ok()?;
            match e["type"].as_str() {
                Some("permission_request") => {
                    let w = Waiting {
                        request_id: e["requestId"].as_str()?.to_owned(),
                        asked: OneByOne::new(vec![e["requestId"].as_str()?.to_owned()]),
                        tool: e["toolName"].as_str()?.to_owned(),
                        input: e["input"].clone(),
                        suggestions: e["suggestions"].as_array()?.clone(),
                        remembers: None,
                        in_message: false,
                        fixed: false,
                        declines: false,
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
/// the agent offers it) and Deny, as PendingPrompt.
fn prompt_of(id: &str, w: &Waiting, agent: &str) -> Value {
    let mut p = Map::new();
    p.insert("status".into(), json!("pending"));
    p.insert("session".into(), json!(id));
    p.insert("id".into(), json!(w.id()));
    p.insert("freeText".into(), json!(!w.fixed));
    if w.tool == "AskUserQuestion" {
        let input = w.now();
        let Some(mut asked) = asked(&input) else {
            let reason = match agent {
                "codex" => format!(
                    "Codex offers more answers than Mesa shows; give one with mesa answer {id} --text \"<answer>\": {}",
                    listed(&input)
                ),
                _ => format!(
                    "Mesa answers one question of up to 8 answers; decline this one with mesa answer {id} --text \"<why>\""
                ),
            };
            return json!({"status": "unsupported", "session": id, "reason": reason});
        };
        let summary = if asked.multi {
            format!("{} (choose one or more: 1,3)", asked.text)
        } else {
            asked.text
        };
        if w.declines {
            asked
                .choices
                .push(json!({"id": "deny", "label": "Decline"}));
        }
        p.insert("kind".into(), json!("question"));
        p.insert("tool".into(), json!(w.tool));
        p.insert("summary".into(), json!(summary));
        p.insert("options".into(), json!(asked.choices));
        return Value::Object(p);
    }
    let mut options = vec![json!({"id": "allow", "label": "Allow"})];
    if !w.suggestions.is_empty() {
        let mut always = json!({"id": "always", "label": "Allow always"});
        if let Some(what) = &w.remembers {
            always["description"] = json!(what);
        }
        options.push(always);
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
    Some(waiting_request(lines, agent)?.map(|w| prompt_of(id, &w, agent)))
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
    let agent = r["agent"].as_str()?;
    let Some(waiting) = waiting_request(&lines, agent)? else {
        return Some(None);
    };
    // The journal outlives the host: a request its process died with waits on nothing now.
    if crate::sessions::host::client::ask(&socket(call, id)?, r#"{"type":"ping"}"#).is_none() {
        return Some(None);
    }
    let prompt = prompt_of(id, &waiting, agent);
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
    agent: &str,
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
        let ask = match agent {
            "codex" => waiting.reply(text),
            _ => json!({"type": "deny", "requestId": request_id, "message": text}),
        };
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
        if text.is_some() && first.is_none() && prompt["freeText"] == false {
            return usage("this question takes one of its answers only".into());
        }
        let question = prompt["kind"] == "question";
        let declined = first.is_some_and(|f| f["id"] == "deny");
        if question && declined && chosen.len() > 1 {
            return usage("choose an answer or deny, not both".into());
        }
        if question && !declined {
            // Several answers to a multi-select question go back joined, as Claude reads them.
            let answer = match first {
                Some(_) => chosen
                    .iter()
                    .map(|o| label(o))
                    .collect::<Vec<_>>()
                    .join(", "),
                None => text.unwrap_or_default().to_owned(),
            };
            let ask = waiting.reply(&answer);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_of_a_codex_that_died_is_not_the_next_ones() {
        let event = |e: Value| json!({"at": "t", "event": e}).to_string();
        let asks = |command: &str| {
            event(
                json!({"id": 0, "method": "item/commandExecution/requestApproval", "params": {"command": command}}),
            )
        };
        let access = event(
            json!({"id": 1, "method": "item/permissions/requestApproval", "params": {"reason": "Read the tides", "permissions": {}}}),
        );
        let started = event(json!({"id": "initialize#1", "result": {}}));
        let summary = |lines: &[&str]| {
            journal_prompt(lines, "a1b2c3d4", "codex")
                .unwrap()
                .map(|p| p["summary"].clone())
        };
        let old = asks("rm tide.txt");
        assert!(summary(&[&started, &old, &access, &started]).is_none());
        let new = asks("touch tide.txt");
        let now = summary(&[&started, &old, &access, &started, &new]);
        assert_eq!(now.unwrap(), "touch tide.txt");
    }
}
