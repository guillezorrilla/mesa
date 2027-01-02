//! The items the bots of a group work on in it, and what happened to each, for its chat and the list
//! beside it.

use serde_json::{Value, json};

use super::{CLOSED, View, closed_at};
use crate::bots::crew::Crew;
use crate::bots::groups::store::group_of;
use crate::bots::items;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::tasks::file::is_closed;

pub(crate) struct Work {
    /// Each with its bot by name: the open ones, then the newest closed.
    pub items: Vec<Value>,
    /// Oldest first, each with its item and the bot that did it.
    pub activity: Vec<Value>,
}

/// The work of `members` in `group`: of a team all its bots have, else what was added in its chats.
/// It has no look at what the sessions do now, as the group is read every few seconds.
pub(crate) fn of(call: &Call, group: &Value, members: &[&Value]) -> Result<Work, Failure> {
    let view = View::still(call)?;
    let team = group.get("team").is_some();
    let (mut open, mut closed, mut activity) = (Vec::new(), Vec::new(), Vec::new());
    for bot in members {
        let graph = items::graph(bot);
        let here = |item: &&Value| team || added_in(&view.crew, item, &group["id"]);
        for item in view.items(&graph).filter(here) {
            let mut entries = items::home_activity::entries(item, &view.crew);
            for entry in &mut entries {
                // A worker's start and end say only which worker.
                let by = entry["by"].as_str().or(entry["worker"].as_str());
                if let Some(who) = by.and_then(|id| view.crew.bot_of(id)) {
                    entry["who"] = json!(who);
                }
            }
            activity.extend(entries);
            let mut row = view.row(item);
            row["bot"] = bot["name"].clone();
            match is_closed(item) {
                true => closed.push((closed_at(item).as_str().unwrap_or_default().to_owned(), row)),
                false => open.push(row),
            }
        }
    }
    open.sort_by_key(|row| row["number"].as_u64());
    closed.sort_by(|(a, _), (b, _)| b.cmp(a));
    open.extend(closed.into_iter().take(CLOSED).map(|(_, row)| row));
    activity.sort_by_key(|e| e["at"].as_str().unwrap_or_default().to_owned());
    Ok(Work {
        items: open,
        activity,
    })
}

/// Whether `item` was added in a chat of the group `id`, or by a worker started there.
fn added_in(crew: &Crew, item: &Value, id: &Value) -> bool {
    let by = items::findings::added_by(item);
    by.and_then(|by| crew.chat_of(by))
        .and_then(|chat| chat["botGroup"].as_str())
        .is_some_and(|of| group_of(of) == group_of(id.as_str().unwrap_or_default()))
}
