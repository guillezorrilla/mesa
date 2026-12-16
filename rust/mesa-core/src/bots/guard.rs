//! One bot's sessions never control another's: what `mesa` refuses when a bot's session runs it.

use crate::bots::crew::{self, Crew};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// Commands that name a session and only read it.
const READS: &[&str] = &[
    "chat",
    "diff",
    "ports",
    "queue list",
    "read",
    "reports",
    "review notes",
    "review responses",
    "sessions controls",
    "show",
];

/// What only the person decides about a bot and its rules: it proposes one in its chat instead.
const PERSONS: &[&str] = &[
    "automations add",
    "automations approve",
    "automations cancel",
    "automations disable",
    "automations enable",
    "automations install",
    "automations remove",
    "automations uninstall",
    "bots checkins",
    "bots fresh",
    "bots goals add",
    "bots goals done",
    "bots goals edit",
    "bots goals pause",
    "bots goals remove",
    "bots goals reopen",
    "bots goals resume",
    "bots heartbeat",
    "bots milestones add",
    "bots milestones done",
    "bots milestones edit",
    "bots milestones pause",
    "bots milestones remove",
    "bots milestones reopen",
    "bots milestones resume",
    "bots pause",
    "bots resume",
];

/// Refuses `call` from a bot's session when it is the person's to decide, when it acts on another bot, or changes a permission mode.
pub(crate) fn check(call: &Call) -> Result<(), Failure> {
    let name = call.name.as_str();
    let persons = PERSONS.contains(&name);
    let to_bot = matches!(
        name,
        "bots ask" | "bots chat" | "bots goals" | "bots reports" | "bots show" | "bots usage"
    );
    let target = if to_bot {
        call.one("name")
    } else {
        call.one("session").filter(|_| !READS.contains(&name))
    };
    if target.is_none() && !persons {
        return Ok(());
    }
    if crate::profile::context::window_id().is_none() || crate::bots::store::list(call)?.is_empty()
    {
        return Ok(());
    }
    let crew = Crew::load(call)?;
    if persons {
        return crew::refuse_from_a_bot(&crew, &format!("mesa {name}"));
    }
    let Some(target) = target else {
        return Ok(());
    };
    let Some(own) = crew.caller_bot() else {
        return Ok(());
    };
    let refuse = |message: String| Err(Failure::new("usage", message));
    if name == "sessions mode" {
        return refuse(format!(
            "the permission mode of a bot's sessions is the person's: {own} cannot change one"
        ));
    }
    let more = call.rest("more").iter().map(String::as_str);
    for target in std::iter::once(target).chain(more) {
        let other = if to_bot {
            Some(target)
        } else {
            crew.bot_of(target)
        };
        if let Some(other) = other.filter(|other| !other.eq_ignore_ascii_case(own)) {
            return refuse(format!(
                "{own}, a bot, cannot act on another bot or read its memory, and {} {other}",
                if to_bot {
                    "this names".to_owned()
                } else {
                    format!("{target} belongs to")
                }
            ));
        }
    }
    Ok(())
}
