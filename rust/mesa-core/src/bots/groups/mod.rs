//! Groups: a few bots and the person in one chat (ADR-0068). A group is a record (store.rs) and what
//! was said in it with whose turn it is (log.rs, round.rs); each member answers in a separate chat of
//! its own (turns.rs).

pub(crate) mod command;
pub(crate) mod log;
pub(crate) mod prompt;
pub(crate) mod round;
pub(crate) mod store;
pub(crate) mod turns;

use serde_json::Value;

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// What each group the bot with the id `id` is in asks of it, for its chats outside the group.
pub(crate) fn pages(call: &Call, id: &Value) -> Result<String, Failure> {
    let groups = store::list(call)?;
    let of = |g: &&Value| g["members"].as_array().is_some_and(|m| m.contains(id));
    let bots = crate::bots::store::list(call)?;
    let page = |group: &Value| {
        let page = prompt::page(group, &store::team(group, &bots));
        let name = group["name"].as_str().unwrap_or_default();
        match page.is_empty() {
            true => page,
            false => format!("\n\nYou are in the group {name}.{page}"),
        }
    };
    Ok(groups.iter().filter(of).map(page).collect())
}
