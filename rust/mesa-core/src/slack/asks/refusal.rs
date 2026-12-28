//! Why an ask never reached its bot, as the ask keeps it and as its thread is told.

use std::path::Path;

use serde_json::Value;

use crate::bots::store::is_paused;
use crate::cli::dispatch::Call;
use crate::slack::asks;
use crate::slack::posting::escape::escaped;
use crate::slack::posting::parts::LONGEST;
use crate::slack::posting::tell::tell;

pub(crate) enum Refusal {
    NoBot,
    Long(usize),
    Paused,
    /// Its bot was removed while it waited.
    Gone,
    /// Its author may not ask any more.
    Barred(&'static str),
    Guardrail(String),
    /// Its thread's session did not take it.
    Session(String),
}

impl Refusal {
    fn error(&self) -> String {
        match self {
            Refusal::NoBot => "no-bot".into(),
            Refusal::Long(_) => "too-long".into(),
            Refusal::Paused => "paused".into(),
            Refusal::Gone => "bot-removed".into(),
            Refusal::Barred(why) => (*why).into(),
            Refusal::Guardrail(reason) => format!("guardrail: {reason}"),
            Refusal::Session(message) => message.clone(),
        }
    }

    /// What the thread is told: nothing of the Mac's own.
    fn said(&self, bots: &[Value], bot: &str, owner: &dyn Fn() -> String) -> String {
        match self {
            Refusal::NoBot if bots.is_empty() => "There is no bot here to ask yet.".into(),
            Refusal::NoBot => {
                let names: Vec<String> = bots
                    .iter()
                    .filter_map(|b| b["name"].as_str().map(escaped))
                    .collect();
                let names = names.join(", ");
                format!("Start with the name of the bot you ask: {names}. Nothing was sent.")
            }
            Refusal::Long(chars) => format!(
                "That is {chars} characters, and an ask has {LONGEST} at most. Nothing was sent."
            ),
            Refusal::Paused => format!("{bot} is paused. Nothing was sent."),
            Refusal::Gone => format!("{bot} is no longer here. Nothing was sent."),
            Refusal::Guardrail(_) | Refusal::Barred(_) => {
                format!(
                    "{}'s Mesa does not let this through. Nothing was sent.",
                    owner()
                )
            }
            Refusal::Session(_) => {
                format!("{bot} could not be asked. Ask again, or ask {}.", owner())
            }
        }
    }
}

/// Why `bot` is not asked `words`, if it is not.
pub(crate) fn unfit(bot: &Value, words: &str) -> Option<Refusal> {
    let chars = words.chars().count();
    if chars > LONGEST {
        return Some(Refusal::Long(chars));
    }
    is_paused(bot).then_some(Refusal::Paused)
}

/// The ask `id`, queued or just typed, failed for `refusal`, and its thread told once.
pub(crate) fn refuse(call: &Call, file: &Path, id: &str, refusal: &Refusal) {
    if asks::fail(file, id, &[asks::QUEUED, asks::SENT], &refusal.error()) != Some(true) {
        return;
    }
    tell(call, file, id, |bots, bot, owner| {
        refusal.said(bots, bot, owner)
    });
}
