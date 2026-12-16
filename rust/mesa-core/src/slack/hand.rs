//! Where an accepted mention goes: it becomes an ask of the bot it names, or of the default one, or
//! its author reads in the thread why not.

use std::path::Path;

use serde_json::{Value, json};

use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::slack::names::name;
use crate::slack::parts::LONGEST;
use crate::slack::refusal::{Refusal, refuse};
use crate::slack::{asks, mentions, prompt, settings, tokens};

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
    let (bot, words) = prompt::words(&slack, &bots, mention);
    let ask =
        asks::open(file, id, bot).ok_or_else(|| Failure::internal("the ask could not be saved"))?;
    let chars = words.chars().count();
    let refusal = match bot {
        None => Refusal::NoBot,
        Some(_) if chars > LONGEST => Refusal::Long(chars),
        Some(bot) if store::is_paused(bot) => Refusal::Paused,
        Some(_) => return Ok(()),
    };
    refuse(call, file, &ask, &refusal);
    Ok(())
}
