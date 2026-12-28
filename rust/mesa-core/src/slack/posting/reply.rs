//! `mesa slack reply`: a bot's answer, posted in the thread of the ask it answers and nowhere else.

use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::decisions::guardrail;
use crate::notifications::hook_notice::hash20;
use crate::shared::state::{self, Lock};
use crate::slack::posting::{parts, post};
use crate::slack::tokens::{self, Tokens};
use crate::slack::{api, asks, mentions, settings};

/// Between two messages: Slack takes about one a second in a channel.
const PAUSE: Duration = Duration::from_secs(1);
/// Slack's codes for a thread Mesa cannot write in, which no second try mends.
const CLOSED: &[&str] = &[
    "channel_not_found",
    "is_archived",
    "not_in_channel",
    "restricted_action",
];

/// The ask `id`, typed into its thread's session and not answered, when this session may answer it.
fn mine(call: &Call, file: &Path, id: &str) -> Result<Value, Failure> {
    let unknown = || Failure::new("unknown_ask", format!("no ask {id}; see mesa slack asks"));
    let mention = asks::find(file, id)
        .filter(|m| m["ask"].get("sentAt").is_some())
        .ok_or_else(unknown)?;
    if mention["ask"]["state"] == asks::ANSWERED {
        let message = format!("ask {id} is answered already: one answer goes to its thread");
        return Err(Failure::new("already_answered", message));
    }
    if crate::profile::context::window_id().is_some() {
        let bot = asks::bot_name(&crate::bots::store::list(call)?, &mention).unwrap_or_default();
        if Crew::load(call)?.caller_bot() != Some(&bot) {
            let message = format!("ask {id} is for {bot}: only its own sessions answer it");
            return Err(Failure::usage(message));
        }
    }
    Ok(mention)
}

/// Refuses `text` when it holds a secret or one of the app's own `tokens`, the stop kept in the
/// Decision log as a send's is.
fn no_secret(call: &Call, id: &str, text: &str, tokens: &Tokens) -> Result<(), Failure> {
    let own = tokens.held(text);
    let secret = match own {
        Some(_) => Some("a token of the Slack app".to_owned()),
        None => guardrail::secret(call, text),
    };
    let Some(secret) = secret else {
        return Ok(());
    };
    // A token broken up is logged as the one it is.
    let text = own.unwrap_or(text);
    guardrail::gate::pass_with(call, "post", id, text, None, [false; 3]);
    let message = format!(
        "blocked: the text holds {secret}, so nothing was posted; take it out and reply again"
    );
    Err(Failure::new("guardrail_blocked", message))
}

pub(crate) fn lock_ask(file: &Path, id: &str, tries: u32) -> Option<Lock> {
    let lock = file.with_file_name(format!("slack-reply-{}.lock", hash20(id)));
    Lock::wait(&lock, tries, 100)?.ok()
}

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    settings::connected(call)?;
    let id = call.arg("ask");
    let file = mentions::file(call);
    let text = match call.one("text") {
        Some(text) => text.to_owned(),
        None => {
            let piped = crate::cli::piped::read_stdin().unwrap_or_default();
            String::from_utf8_lossy(&piped).into_owned()
        }
    };
    if text.trim().is_empty() {
        let message = "nothing to post: give the answer as text or on stdin";
        return Err(Failure::usage(message));
    }
    // Protect this ask even while another reply has the channel.
    let busy = || Failure::new("locked", "another answer is being posted; try again");
    let _ask = lock_ask(&file, id, 1200).ok_or_else(busy)?;
    let lock = file.with_file_name("slack-reply.lock");
    let _lock = Lock::wait(&lock, 1200, 100)
        .and_then(Result::ok)
        .ok_or_else(busy)?;
    let mention = mine(call, &file, id)?;
    let tokens = tokens::of(call)?.ok_or_else(settings::not_connected)?;
    no_secret(call, id, &text, &tokens)?;
    let parts = parts::parts(&text);
    // The same text given again goes on where it stopped.
    let digest = hash20(&text);
    let before = &mention["ask"]["posted"];
    let mut posted: Vec<String> = match before["text"] == *digest {
        true => serde_json::from_value(before["messages"].clone()).unwrap_or_default(),
        false => Vec::new(),
    };
    let any = [asks::SENT, asks::FAILED];
    for part in &parts[posted.len().min(parts.len())..] {
        if !posted.is_empty() {
            std::thread::sleep(PAUSE);
        }
        match post::post(&tokens.bot, &mention, part) {
            Ok(ts) => {
                posted.push(ts);
                let _ = asks::change(&file, id, &any, |ask| {
                    let kept = json!({"text": digest, "messages": posted});
                    ask.insert("posted".into(), kept);
                });
            }
            Err(refused) => return Err(not_posted(&file, id, &refused, posted.len(), parts.len())),
        }
    }
    let kept = asks::change(&file, id, &any, |ask| {
        for done in ["error", "slackError", "posted"] {
            ask.shift_remove(done);
        }
        ask.insert("state".into(), json!(asks::ANSWERED));
        ask.insert("answeredAt".into(), json!(state::now_iso()));
    });
    let mut data = json!({"ask": id, "ts": posted[0], "messages": posted});
    let mut said = format!("answered ask {id} in its thread");
    let unkept = kept.is_none().then(|| {
        "the answer was posted, but that could not be saved; do not post it again".to_owned()
    });
    crate::cli::output::add_warning(&mut data, &mut said, unkept);
    Ok(say_data(call.json, &data, &said))
}

/// What the bot is told of a message Slack did not take, kept with the ask, which fails when no
/// second try can mend it.
fn not_posted(file: &Path, id: &str, refused: &api::Refused, posted: usize, of: usize) -> Failure {
    let code = &refused.code;
    let for_good = refused.token() || CLOSED.contains(&code.as_str());
    if for_good {
        let _ = asks::fail(file, id, &[asks::SENT, asks::FAILED], code);
    } else {
        asks::note(file, id, code);
    }
    let what = match posted {
        0 => "nothing was posted".to_owned(),
        n => format!("{n} of {of} messages were posted"),
    };
    let next = match for_good {
        true if refused.token() => "the person must connect Slack again (mesa slack connect)",
        true => "Mesa cannot write in that channel: the app must be in it, so tell the person",
        false if posted > 0 => "give the same text again in a minute: the rest is posted",
        false => "try again in a minute",
    };
    let message = format!("Slack did not take the answer: {code}; {what}. {next}");
    Failure::new("agent_unavailable", message).with(json!({"slack": code, "posted": posted}))
}
