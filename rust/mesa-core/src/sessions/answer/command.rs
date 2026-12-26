//! `mesa answer` (sessions/service/answer.ts over sessions/answer/answer.ts `answerPrompt`): a
//! person's answer to the prompt a session's pane shows, its option's keys pressed or its typed
//! answer sent, kept in a receipt (kind `answer`); a Structured session's goes to its host.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::agents::reading::prompt_readers::Asked;
use crate::cli::dispatch::Call;
use crate::cli::output::{fail_with, say_data, usage_error};
use crate::sessions::answer::questions::{self, Replies, Reply};

/// A stale answer (`stale`): the prompt answered is no longer the one waiting.
pub(crate) fn stale(json: bool, message: &str) -> ExitCode {
    let message = format!("stale answer: {message}");
    fail_with(json, "usage", &message, Some(json!({"stale": true})))
}

/// What the answer's receipt needs, settled before anything is answered.
struct Parts {
    secrets: Vec<String>,
    /// The typed text as the receipt keeps it, and the command line with it shortened.
    kept: Option<(String, Vec<String>)>,
    /// Of a prompt of several questions: which it answers, and the answers as the receipt has them.
    several: Option<(String, String)>,
    argv: Vec<String>,
    vault: Result<std::path::PathBuf, String>,
    profile: String,
}

impl Parts {
    fn new(call: &Call, text: Option<&str>) -> Result<Parts, ExitCode> {
        let config = crate::profile::config::loaded(call)?;
        let secrets = crate::profile::config::secrets(&config);
        // The prelude read the command line as UTF-8, so it reads here too.
        let kept = text
            .map(|text| crate::receipts::write::receipt_text(text, &secrets).unwrap_or_default());
        let argv = match &kept {
            Some((_, argv)) => argv.clone(),
            None => crate::cli::dispatch::argv().unwrap_or_default(),
        };
        // A vault whose folder does not read takes no receipt: the answer goes on, warned.
        let vault = crate::receipts::write::vault_of(Some(&config))
            .unwrap_or_else(|| Err("no receipt: the vault does not read".into()));
        Ok(Parts {
            vault,
            profile: crate::profile::context::current(call),
            secrets,
            kept,
            several: None,
            argv,
        })
    }

    /// The parts of an answer to a prompt's `asked`, and what its receipt keeps of `replies`.
    fn of_questions(
        call: &Call,
        text: Option<&str>,
        asked: &[Asked],
        replies: &Replies,
    ) -> Result<(Parts, Map<String, Value>), ExitCode> {
        let mut parts = Parts::new(call, call.values.value("answers").or(text))?;
        // Its command line stays shortened; the words are each question's own.
        parts.kept = None;
        let short = |text: &str| {
            crate::receipts::write::receipt_text(text, &parts.secrets)
                .map(|(short, _)| short)
                .unwrap_or_default()
        };
        let what = match replies.as_slice() {
            [(at, _)] => format!("question {}", at + 1),
            all => format!("{} questions", all.len()),
        };
        let cut = |(at, r): &(usize, Reply)| {
            let text = r.text.as_deref().map(short);
            (*at, Reply { text, ..r.clone() })
        };
        let said = questions::all_said(asked, &replies.iter().map(cut).collect());
        let kept = Map::from_iter([("answers".to_owned(), questions::kept(replies, short))]);
        let said = crate::shared::text::redact::text(&said, &parts.secrets);
        parts.several = Some((what, said));
        Ok((parts, kept))
    }

    /// The answer kept in its receipt (service/answer.ts): prompt `key` of record `r`,
    /// `(kind, summary)`, the option chosen and the answer as a person reads it, and what it
    /// says; `by` names a coordinator that answered for a person, with its reason, or holds the
    /// answers to several questions.
    #[allow(clippy::too_many_arguments)]
    fn finish(
        self,
        call: &Call,
        r: &Value,
        key: &str,
        (kind, summary): (&str, &str),
        (option, option_id): (Option<&str>, Option<&str>),
        given: &str,
        by: Option<&Map<String, Value>>,
    ) -> (Value, String) {
        let id = r["id"].as_str().unwrap_or_default();
        let agent = r["agent"].as_str().unwrap_or_default();
        let asked = call.values.value("prompt");
        let mut inputs = Map::new();
        inputs.insert("session".into(), json!(id));
        inputs.insert(
            "via".into(),
            json!(call.values.value("via").unwrap_or("cli")),
        );
        if let Some(asked) = asked {
            inputs.insert("prompt".into(), json!(asked));
        }
        if let Some(option) = option {
            inputs.insert("option".into(), json!(option));
        }
        if let Some(by) = by {
            inputs.extend(by.clone());
        }
        if let Some((short, _)) = &self.kept {
            inputs.insert("text".into(), json!(short));
        }
        let recorded_answer = match (&self.kept, option_id) {
            _ if self.several.is_some() => self.several.as_ref().map_or("", |s| &s.1).to_owned(),
            (Some((short, _)), None) => short.clone(),
            _ => crate::shared::text::redact::text(given, &self.secrets),
        };
        let outputs = json!({
            "prompt": key,
            "kind": kind,
            "summary": crate::shared::text::redact::text(summary, &self.secrets),
            "answer": recorded_answer,
        });
        let action = crate::receipts::write::Action {
            kind_type: "action",
            kind: "answer",
            summary: format!(
                "Answered session {id}'s {kind} prompt: {}{}",
                option_id.unwrap_or(self.several.as_ref().map_or("typed", |s| &s.0)),
                by.and_then(|b| b.get("by")?.as_str())
                    .map_or(String::new(), |c| format!(", for coordinator {c}"))
            ),
            project: r["project"].as_str().map(str::to_owned),
            session: Some(id.to_owned()),
            agent: (agent != "terminal").then(|| agent.to_owned()),
            inputs: Value::Object(inputs),
            outputs,
            ..Default::default()
        };
        let (receipt, warning) =
            crate::receipts::write::kept(self.vault, &self.profile, &self.argv, action);
        let mut data = Map::new();
        data.insert("answered".into(), json!(true));
        data.insert("session".into(), json!(id));
        data.insert("prompt".into(), json!(key));
        data.insert("kind".into(), json!(kind));
        if let Some(o) = option_id {
            data.insert("option".into(), json!(o));
        }
        data.insert("answer".into(), json!(given));
        data.insert("receipt".into(), receipt);
        let mut text = format!("answered {id}'s {kind}: {given}");
        if let Some(warning) = warning {
            text.push_str(&format!("\nwarning: {warning}"));
            data.insert("warning".into(), json!(warning));
        }
        (Value::Object(data), text)
    }
}

/// What an answer to a prompt's `asked` says, with the places of the questions `left` open: the
/// prompt is sent to the agent once none is.
fn told(
    call: &Call,
    r: &Value,
    (key, asked): (&str, &[Asked]),
    replies: &Replies,
    (parts, kept): (Parts, Map<String, Value>),
    left: &[usize],
) -> (Value, String) {
    let about = ("question", questions::summary(asked));
    let given = questions::all_said(asked, replies);
    let about = (about.0, about.1.as_str());
    let (mut data, mut text) = parts.finish(call, r, key, about, (None, None), &given, Some(&kept));
    data["sent"] = json!(left.is_empty());
    if !left.is_empty() {
        let open: Vec<usize> = left.iter().map(|at| at + 1).collect();
        let named: Vec<String> = open.iter().map(usize::to_string).collect();
        text.push_str(&format!(
            "\nstill open: question {}; the answers are sent once each has one",
            named.join(", ")
        ));
        data["left"] = json!(open);
    }
    (data, text)
}

/// A session's pane as the dialog is driven through it.
struct SessionPane {
    socket: String,
    target: (String, String),
}

impl crate::sessions::answer::dialog::Pane for SessionPane {
    fn press(&mut self, key: &str) -> Result<(), crate::sessions::window::tmux::Failed> {
        let target = (self.target.0.as_str(), self.target.1.as_str());
        crate::sessions::window::tmux::on_window(&self.socket, target, "send-keys", &[key])
            .map(|_| ())
    }

    fn enter(&mut self, text: &str) -> Result<(), crate::sessions::window::tmux::Failed> {
        let target = (self.target.0.as_str(), self.target.1.as_str());
        let delay = crate::sessions::input::send::submit_delay("claude");
        crate::sessions::window::tmux::send_text(&self.socket, target, text, false, delay)
    }

    fn read(&mut self) -> Result<String, crate::sessions::window::tmux::Failed> {
        let target = (self.target.0.as_str(), self.target.1.as_str());
        crate::sessions::answer::pending::tail(&self.socket, target)
    }

    fn pause(&mut self) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// An answer to the prompt of several questions, or of several choices, session `id`'s pane
/// shows: read again while no other answer is being given, as two at once would mix their keys.
fn in_dialog(
    call: &Call,
    id: &str,
    (option, text): (Option<&str>, Option<&str>),
) -> Option<Result<(Value, String), ExitCode>> {
    let json = call.json;
    let sessions = crate::profile::context::path_of(call, "sessions");
    let file = Path::new(&sessions).join(format!("{id}.answer"));
    let answered = crate::shared::locked::with_file_lock(&file, || {
        let read = match crate::sessions::answer::pending::read(call, id)? {
            Ok(read) => read,
            Err(failed) => return Some(Err(failed.answer(json))),
        };
        let found = read.prompt.filter(|(p, _)| !p.questions.is_empty());
        let asked = call.values.value("prompt");
        let Some((prompt, key)) = found.filter(|(_, key)| asked.is_none_or(|a| a == key)) else {
            let message =
                format!("session {id} now waits on another prompt (see mesa prompt {id})");
            return Some(Err(stale(json, &message)));
        };
        let replies = match questions::replies(call, &prompt.questions, option, text) {
            Ok(replies) => replies,
            Err(message) => return Some(Err(usage_error(json, &message))),
        };
        let parts = match Parts::of_questions(call, text, &prompt.questions, &replies) {
            Ok(parts) => parts,
            Err(code) => return Some(Err(code)),
        };
        let mut pane = SessionPane {
            socket: crate::sessions::window::tmux::socket(call)?,
            target: read.target,
        };
        let left =
            match crate::sessions::answer::dialog::give(&mut pane, &prompt.questions, &replies) {
                Ok(left) => left,
                Err(failed) => return Some(Err(failed.print(json))),
            };
        let of = (key.as_str(), prompt.questions.as_slice());
        Some(Ok(told(call, &read.record, of, &replies, parts, &left)))
    });
    match answered {
        Ok(answered) => answered,
        Err(failure) => Some(Err(failure.answer(json))),
    }
}

/// A Structured session's answer, through its host (structured.ts).
fn structured(
    call: &Call,
    r: &Value,
    (option, text, typed): (Option<&str>, Option<&str>, Option<&str>),
    by: Option<&Map<String, Value>>,
) -> Option<Result<(Value, String), ExitCode>> {
    let json = call.json;
    let id = r["id"].as_str().unwrap_or_default();
    let Some(found) = crate::sessions::host::structured::found(call, r)? else {
        let message = format!("session {id} waits on no prompt Mesa can answer now");
        return Some(Err(stale(json, &message)));
    };
    let key = found.0.id().to_owned();
    if call.values.value("prompt").is_some_and(|a| a != key) {
        let message = format!("session {id} now waits on another prompt (see mesa prompt {id})");
        return Some(Err(stale(json, &message)));
    }
    if let Some(code) =
        by.and_then(|_| coordinator_refusal(json, found.1["kind"].as_str().unwrap_or_default()))
    {
        return Some(Err(code));
    }
    if !found.0.together.is_empty() {
        let asked = &found.0.together;
        let replies = match questions::replies(call, asked, option, text) {
            Ok(replies) => replies,
            Err(message) => return Some(Err(usage_error(json, &message))),
        };
        let parts = match Parts::of_questions(call, text, asked, &replies) {
            Ok(parts) => parts,
            Err(code) => return Some(Err(code)),
        };
        let given =
            crate::sessions::host::structured::answer_together(call, id, &found.0, &replies);
        return Some(match given? {
            Ok(left) => Ok(told(call, r, (&key, asked), &replies, parts, &left)),
            Err(failed) => Err(failed.print(json)),
        });
    }
    let parts = match Parts::new(call, text) {
        Ok(parts) => parts,
        Err(code) => return Some(Err(code)),
    };
    let answered = match crate::sessions::host::structured::answer(
        call,
        id,
        r["agent"].as_str()?,
        &found,
        option,
        typed,
    )? {
        Ok(answered) => answered,
        Err(failed) => return Some(Err(failed.print(json))),
    };
    let (waiting, prompt) = &found;
    let pending = prompt["status"] == "pending";
    // A pending prompt the host wrote has its kind and summary.
    let kind = if pending {
        prompt["kind"].as_str().unwrap_or_default()
    } else {
        "question"
    };
    let summary = if pending {
        prompt["summary"].as_str().unwrap_or_default()
    } else {
        waiting.tool.as_str()
    };
    let option = answered.option.as_deref();
    let chosen = (option, option);
    Some(Ok(parts.finish(
        call,
        r,
        &key,
        (kind, summary),
        chosen,
        &answered.answer,
        by,
    )))
}

/// A coordinator answers a permission prompt only: never a question (or anything else Mesa reads).
fn coordinator_refusal(json: bool, kind: &str) -> Option<ExitCode> {
    (kind != "permission").then(|| {
        usage_error(
            json,
            "a coordinator answers only a permission prompt; a person answers this one",
        )
    })
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let id = call.arg("session");
    let via = call.values.value("via").unwrap_or("cli");
    if !["cli", "app", "phone"].contains(&via) {
        return Some(usage_error(json, "--via must be one of cli, app, phone"));
    }
    if crate::profile::context::window_id().is_some() {
        let message = format!("only a person answers a prompt; answer it there (mesa attach {id})");
        return Some(usage_error(json, &message));
    }
    let option = call.one("option").or(call.values.value("option"));
    Some(
        match given(call, id, option, call.values.value("text"), None)? {
            Ok((data, text)) => say_data(json, &data, &text),
            Err(code) => code,
        },
    )
}

/// Session `id`'s prompt answered with `option` or `text` (exactly one, but a Structured
/// session's deny may take both), checked against `--prompt` when given; `by` names the
/// coordinator answering for a person (`mesa reports deny|allow`), whose answer goes in the
/// receipt and may answer only a permission prompt. What it says, or the refusal it printed.
pub(crate) fn given(
    call: &Call,
    id: &str,
    option: Option<&str>,
    text: Option<&str>,
    by: Option<&Map<String, Value>>,
) -> Option<Result<(Value, String), ExitCode>> {
    let json = call.json;
    let asked = call.values.value("prompt");
    let typed = text.map(crate::shared::text::untrusted::typeable);
    if typed
        .as_deref()
        .is_some_and(|t| crate::shared::formats::schema::js_trim(t).is_empty())
    {
        return Some(Err(usage_error(
            json,
            "nothing to answer: the text is empty",
        )));
    }
    if let Some(code) = crate::sessions::record::lookups::session(call, id) {
        return Some(Err(code));
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    // lookups::session answered for a session with no record: one not got here does not read.
    let Some(r) = crate::sessions::record::store::get(Path::new(&dir), id) else {
        let file = Path::new(&dir).join(format!("{id}.json"));
        return Some(Err(crate::profile::fresh::unread(&file).answer(json)));
    };
    let r = Value::Object(r);
    if r["view"] == "structured" {
        return structured(call, &r, (option, text, typed.as_deref()), by);
    }
    let read = match crate::sessions::answer::pending::read(call, id)? {
        Ok(read) => read,
        Err(failed) => return Some(Err(failed.answer(json))),
    };
    let several = |(p, _): &(super::pending::Prompt, String)| !p.questions.is_empty();
    if read.prompt.as_ref().is_some_and(several) {
        if let Some(code) = by.and_then(|_| coordinator_refusal(json, "question")) {
            return Some(Err(code));
        }
        return in_dialog(call, id, (option, text));
    }
    if option.is_none() == text.is_none() {
        let message = if text.is_none() {
            "pass an option or --text"
        } else {
            "pass an option or --text, not both"
        };
        return Some(Err(usage_error(json, message)));
    }
    let Some((prompt, key)) = read.prompt else {
        return Some(Err(stale(
            json,
            &format!("session {id} waits on no prompt Mesa can answer now"),
        )));
    };
    if asked.is_some_and(|a| a != key) {
        let message = format!("session {id} now waits on another prompt (see mesa prompt {id})");
        return Some(Err(stale(json, &message)));
    }
    if let Some(code) = by.and_then(|_| coordinator_refusal(json, prompt.kind)) {
        return Some(Err(code));
    }
    // What is pressed, settled before the first key.
    // Exactly one of an option and a text was given (refused above otherwise).
    let (keys, chosen): (Vec<&str>, _) = if typed.is_some() {
        let Some(free) = &prompt.free_text else {
            return Some(Err(usage_error(
                json,
                "this prompt takes no typed answer; choose an option",
            )));
        };
        (vec![free.as_str()], None)
    } else {
        let option = option.unwrap_or_default();
        let Some(found) = prompt.options.iter().find(|o| o.option["id"] == option) else {
            let ids: Vec<&str> = prompt
                .options
                .iter()
                .filter_map(|o| o.option["id"].as_str())
                .collect();
            let message = format!(
                "no option {option} on this prompt; choose one of: {}",
                ids.join(", ")
            );
            return Some(Err(usage_error(json, &message)));
        };
        (found.keys.clone(), Some(found))
    };
    let parts = match Parts::new(call, text) {
        Ok(parts) => parts,
        Err(code) => return Some(Err(code)),
    };
    let r = &read.record;
    let agent = r["agent"].as_str().unwrap_or_default();
    // Pressed from here.
    let socket = crate::sessions::window::tmux::socket(call).unwrap_or_default();
    let target = (read.target.0.as_str(), read.target.1.as_str());
    for k in &keys {
        if let Err(failed) =
            crate::sessions::window::tmux::on_window(&socket, target, "send-keys", &[k])
        {
            return Some(Err(failed.print(json)));
        }
    }
    if let Some(typed) = &typed {
        let delay = crate::sessions::input::send::submit_delay(agent);
        if let Err(failed) =
            crate::sessions::window::tmux::send_text(&socket, target, typed, false, delay)
        {
            return Some(Err(failed.print(json)));
        }
    }
    let given = match chosen {
        Some(o) => o.option["label"].as_str().unwrap_or_default().to_owned(),
        None => typed.clone().unwrap_or_default(),
    };
    let option_id = chosen.and_then(|o| o.option["id"].as_str());
    let about = (prompt.kind, prompt.summary.as_str());
    let chosen = (option, option_id);
    Some(Ok(parts.finish(call, r, &key, about, chosen, &given, by)))
}
