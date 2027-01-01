//! One bot's sessions never control another's: what `mesa` refuses when a bot's session runs it.

use crate::bots::crew::{self, Crew};
use crate::bots::projects;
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

/// What only the person decides about a bot and its rules, each with the words after `mesa bots
/// propose` that ask for it: none for what a bot cannot propose.
const PERSONS: &[(&str, &str)] = &[
    ("automations add", "rule \"<rule>\""),
    ("automations approve", ""),
    ("automations cancel", ""),
    ("automations disable", "rule \"<rule>\""),
    ("automations edit", "rule \"<rule>\""),
    ("automations enable", "rule \"<rule>\""),
    ("automations install", ""),
    ("automations remove", "rule --remove <name>"),
    ("automations run", ""),
    ("automations uninstall", ""),
    (
        "bots checkins",
        "check-ins --daily on|off --weekly <weekday>|off --monthly on|off",
    ),
    ("bots chats close", ""),
    ("bots chats start", ""),
    ("bots create", "new-bot <name> --goal \"<goal>\""),
    ("bots dashboard discard", ""),
    ("bots dashboard keep", ""),
    ("bots export", ""),
    ("bots fresh", ""),
    ("bots goals add", "goal \"<text>\""),
    ("bots goals done", "goal --id <goal> --state done"),
    ("bots goals edit", "goal \"<text>\" --id <goal>"),
    ("bots goals pause", "goal --id <goal> --state paused"),
    ("bots goals remove", "goal --id <goal> --state done"),
    ("bots goals reopen", "goal --id <goal> --state active"),
    ("bots goals resume", "goal --id <goal> --state active"),
    ("bots heartbeat", "heartbeat on|off --every 30m|1h|2h|4h"),
    ("bots import", ""),
    ("bots items check", ""),
    ("bots items seen", ""),
    ("bots items snooze", ""),
    ("bots look dismiss", ""),
    ("bots look now", ""),
    ("bots look schedule", ""),
    ("bots look start", ""),
    ("bots memory tidy", ""),
    ("bots memory undo", ""),
    ("bots memory upkeep", ""),
    ("bots milestones add", MILESTONES),
    ("bots milestones done", MILESTONES),
    ("bots milestones edit", MILESTONES),
    ("bots milestones pause", MILESTONES),
    ("bots milestones remove", MILESTONES),
    ("bots milestones reopen", MILESTONES),
    ("bots milestones resume", MILESTONES),
    ("bots pause", ""),
    ("bots remove", ""),
    ("bots resume", ""),
    ("bots suggest", ""),
    ("bots suggest accept", ""),
    ("bots suggest dismiss", ""),
    ("bots set", "model|permission-mode|skills|rename <value>"),
    // They show what another bot is.
    ("library improvements", ""),
    ("library propose-bot", ""),
];
const MILESTONES: &str =
    "milestones <goal> '[{text: ..., measure: ..., target: ...}, {id: ..., state: ...}]'";

/// What changes the tickets a project follows.
const FOLLOWS: &[&str] = &[
    "tickets follow",
    "tickets tracker",
    "tickets unfollow",
    "tickets views add",
    "tickets views remove",
    "tickets views rename",
];

/// Refuses `call` from a bot's session when it is the person's to decide, when it acts on another bot, or changes a permission mode.
pub(crate) fn check(call: &Call) -> Result<(), Failure> {
    crate::bots::advisor::link::guard(call)?;
    let name = call.name.as_str();
    let persons = PERSONS.iter().find(|(person, _)| *person == name);
    let to_bot = matches!(
        name,
        "bots apps"
            | "bots ask"
            | "bots chat"
            | "bots chats"
            | "bots dashboard"
            | "bots goals"
            | "bots proposals"
            | "bots items"
            | "bots items add"
            | "bots look"
            | "bots memory"
            | "bots reports"
            | "bots show"
            | "bots usage"
            | "bots waits"
            | "bots waits add"
            | "bots waits cancel"
    );
    // What its projects follow is what it may change (tickets/kept.rs).
    if FOLLOWS.contains(&name)
        && let Some(bot) = projects::kept_caller(call)?
    {
        return Err(projects::outside(
            &bot,
            "change the ticket views its projects follow",
        ));
    }
    let target = if to_bot {
        call.one("name")
    } else {
        call.one("session").filter(|_| !READS.contains(&name))
    };
    if target.is_none() && persons.is_none() {
        return Ok(());
    }
    if crate::profile::context::window_id().is_none() || crate::bots::store::list(call)?.is_empty()
    {
        return Ok(());
    }
    let crew = Crew::load(call)?;
    if let Some((_, proposal)) = persons {
        return crew::refuse_from_a_bot(&crew, &format!("mesa {name}")).map_err(|mut refused| {
            if !proposal.is_empty() {
                refused.message.push_str(&format!(
                    "; propose it: mesa bots propose {proposal} --reason \"<why>\""
                ));
            }
            refused
        });
    }
    let Some(target) = target else {
        return Ok(());
    };
    let Some(own) = crew.caller_bot() else {
        return Ok(());
    };
    let refuse = |message: String| Err(Failure::usage(message));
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
