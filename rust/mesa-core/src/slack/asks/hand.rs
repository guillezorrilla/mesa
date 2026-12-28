//! Where an accepted mention goes: it becomes an ask of the bot it names, else of the one that answers
//! in its thread, else of the default one, or its author reads in the thread why not.

use std::path::Path;

use serde_json::{Value, json};

use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::slack::asks::prompt;
use crate::slack::asks::refusal::{Refusal, refuse, unfit};
use crate::slack::asks::threads;
use crate::slack::people::names::name;
use crate::slack::{asks, default_bot, mentions, settings, tokens};

/// Takes `mention` (slack/mentions.rs `of`), accepted, whose text stays until it is typed or refused,
/// so one whose listener died in here comes again, with the same `id`.
pub(crate) fn hand(call: &Call, file: &Path, mention: &Value) -> Result<(), Failure> {
    let Some(slack) = settings::read(call)? else {
        return Ok(());
    };
    let bots = store::list(call)?;
    let id = mention["id"].as_str().unwrap_or_default();
    if let (Some(token), Some(user)) = (tokens::bot(call), mention["user"].as_str())
        && let Ok(Some(name)) = name(&token, user)
    {
        let _ = mentions::edit(
            file,
            |m| m["id"] == id,
            |m| m.insert("name".into(), json!(name)),
        );
    }
    let (named, words) = prompt::words(&slack, &bots, mention);
    let bot = match named {
        Some(named) => Some(named),
        None => {
            threads::answers(call, file, &bots, mention)?.or_else(|| default_bot::of(&slack, &bots))
        }
    };
    let ask =
        asks::open(file, id, bot).ok_or_else(|| Failure::internal("the ask could not be saved"))?;
    let refusal = match bot {
        Some(bot) => unfit(bot, &words),
        None => Some(Refusal::NoBot),
    };
    if let Some(refusal) = refusal {
        refuse(call, file, &ask, &refusal);
    }
    Ok(())
}
