//! Where an accepted mention goes: it becomes an ask of the bot it names, or of the default one, or
//! its author reads in the thread why not.

use std::path::Path;

use serde_json::{Value, json};

use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::slack::names::{escaped, name, owner};
use crate::slack::{asks, mentions, post, prompt, settings, tokens};

/// The longest ask, in characters.
const LONGEST: usize = 4000;

/// Why an ask never reached its bot, as the ask keeps it.
pub(crate) enum No {
    Bot,
    Long(usize),
    Paused,
    /// Its bot was removed while it waited.
    Gone,
    Guardrail(String),
    /// Its Home did not take it.
    Home(String),
}

impl No {
    fn error(&self) -> String {
        match self {
            No::Bot => "no-bot".into(),
            No::Long(_) => "too-long".into(),
            No::Paused => "paused".into(),
            No::Gone => "bot-removed".into(),
            No::Guardrail(reason) => format!("guardrail: {reason}"),
            No::Home(message) => message.clone(),
        }
    }

    /// What the thread is told: nothing of the Mac's own.
    fn said(&self, bots: &[Value], bot: &str, owner: &str) -> String {
        match self {
            No::Bot if bots.is_empty() => "There is no bot here to ask yet.".into(),
            No::Bot => {
                let names: Vec<String> = bots
                    .iter()
                    .filter_map(|b| b["name"].as_str().map(escaped))
                    .collect();
                let names = names.join(", ");
                format!("Start with the name of the bot you ask: {names}. Nothing was sent.")
            }
            No::Long(chars) => format!(
                "That is {chars} characters, and an ask has {LONGEST} at most. Nothing was sent."
            ),
            No::Paused => format!("{bot} is paused. Nothing was sent."),
            No::Gone => format!("{bot} is no longer here. Nothing was sent."),
            No::Guardrail(_) => {
                format!("{owner}'s Mesa does not let this through. Nothing was sent.")
            }
            No::Home(_) => {
                format!("{bot} could not be asked. Ask again, or ask {owner}.")
            }
        }
    }
}

/// Takes `mention` (slack/mentions.rs `of`), accepted, whose text stays until it is typed or refused,
/// so one whose listener died in here comes again, with the same `id`.
pub(crate) fn hand(call: &Call, file: &Path, mention: &Value) -> Result<(), Failure> {
    let Some(slack) = settings::read(call)? else {
        return Ok(());
    };
    let bots = store::list(call)?;
    let id = mention["id"].as_str().unwrap_or_default();
    if let (Some(token), Some(user)) = (token(call), mention["user"].as_str())
        && let Ok(Some(name)) = name(&token, user)
    {
        let _ = mentions::edit(
            file,
            |m| m["id"] == id,
            |m| m.insert("name".into(), json!(name)),
        );
    }
    let (bot, words) = words(&slack, &bots, mention);
    let ask =
        asks::open(file, id, bot).ok_or_else(|| Failure::internal("the ask could not be saved"))?;
    let chars = words.chars().count();
    let no = match bot {
        None => No::Bot,
        Some(_) if chars > LONGEST => No::Long(chars),
        Some(bot) if store::is_paused(bot) => No::Paused,
        Some(_) => return Ok(()),
    };
    refuse(call, file, &ask, &no);
    Ok(())
}

/// The bot `mention` asks and what it asks: the one it names, else the default one.
pub(crate) fn words<'a>(
    slack: &Value,
    bots: &'a [Value],
    mention: &Value,
) -> (Option<&'a Value>, String) {
    let text = mention["text"].as_str().unwrap_or_default();
    let app = slack["botUserId"].as_str().unwrap_or_default();
    let (named, words) = prompt::asked(bots, text, app);
    (named.or_else(|| default(slack, bots)), words)
}

/// The bot asked when a mention names none.
pub(crate) fn default<'a>(slack: &Value, bots: &'a [Value]) -> Option<&'a Value> {
    store::by_id(bots, slack.get("defaultBot")?)
}

/// The bot token, none when the Keychain has none or does not answer.
pub(crate) fn token(call: &Call) -> Option<String> {
    let tokens = tokens::read(&crate::profile::context::current(call)).ok()??;
    Some(tokens.bot)
}

/// The ask `id`, queued or just typed, failed for `no`, and its thread told once.
pub(crate) fn refuse(call: &Call, file: &Path, id: &str, no: &No) {
    if asks::fail(file, id, &[asks::QUEUED, asks::SENT], &no.error()) != Some(true) {
        return;
    }
    say(call, file, id, |bots, bot, owner| no.said(bots, bot, owner));
}

/// What `text` makes of the bots, the ask's bot and the app's owner, posted in the thread of the ask
/// `id`; a message that is not posted is the ask's error.
pub(crate) fn say(
    call: &Call,
    file: &Path,
    id: &str,
    text: impl FnOnce(&[Value], &str, &str) -> String,
) {
    let (Some(mention), Some(token)) = (asks::find(file, id), token(call)) else {
        return;
    };
    let bots = store::list(call).unwrap_or_default();
    let slack = settings::read(call).ok().flatten().unwrap_or_default();
    let bot = asks::bot_name(&bots, &mention).unwrap_or_default();
    let text = text(&bots, &escaped(&bot), &owner(&token, &slack));
    if let Err(refused) = post::post(&token, &mention, &text) {
        eprintln!("{id}: the thread was not told: {}", refused.code);
        asks::note(file, id, &refused.code);
    }
}
