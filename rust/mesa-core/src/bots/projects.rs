//! The projects of a bot: its main one, where its chat runs, and the others it works on, and what
//! `onlyProjects` refuses it everywhere else.

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// The projects of `bot` beside its main one.
pub(crate) fn others(bot: &Value) -> Vec<&str> {
    let others = bot["otherProjects"].as_array().into_iter().flatten();
    others.filter_map(Value::as_str).collect()
}

/// Every project of `bot`, its main one first.
pub(crate) fn of(bot: &Value) -> Vec<&str> {
    bot["project"]
        .as_str()
        .into_iter()
        .chain(others(bot))
        .collect()
}

pub(crate) fn has(bot: &Value, project: &str) -> bool {
    of(bot).contains(&project)
}

/// Whether Mesa keeps `bot` to its projects.
pub(crate) fn only(bot: &Value) -> bool {
    bot["onlyProjects"] == true
}

/// The main project is never one of the others too, whichever of the two was set last.
pub(crate) fn settle(bot: &mut Value) {
    let main = bot["project"].clone();
    let Some(Value::Array(others)) = bot.get_mut("otherProjects") else {
        return;
    };
    others.retain(|project| *project != main);
    if others.is_empty()
        && let Some(bot) = bot.as_object_mut()
    {
        bot.shift_remove("otherProjects");
    }
}

/// Refused when `bot` has other projects or is kept to its projects with no main one, when its main
/// one or an other it did not have yet is not registered, and when it is kept to them and advises one that is not its own.
pub(crate) fn checked(call: &Call, bot: &Value) -> Result<(), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    if bot["project"].is_null() && (only(bot) || !others(bot).is_empty()) {
        return Err(Failure::usage(format!(
            "{name} has no project: give it a main one first, where its chat runs"
        )));
    }
    // One unregistered since must not stop a change of something else.
    let bots = store::list(call)?;
    let was = bots.iter().find(|was| was["id"] == bot["id"]);
    let had = was.map(others).unwrap_or_default();
    for project in of(bot) {
        if bot["project"] == project || !had.contains(&project) {
            crate::projects::registry::registered_failure(call, project)?;
        }
    }
    let mut advised = bot["advises"].as_array().into_iter().flatten();
    let advised = advised.find(|p| *p != "this" && !p.as_str().is_some_and(|p| has(bot, p)));
    match advised.and_then(Value::as_str).filter(|_| only(bot)) {
        Some(project) => Err(Failure::usage(format!(
            "{name} is kept to its projects, so it cannot advise {project}: change advises first"
        ))),
        None => Ok(()),
    }
}

/// Refuses `bot` to do `what` in `project` when it is kept to its projects and that is none of them.
pub(crate) fn keep(bot: &Value, project: &str, what: &str) -> Result<(), Failure> {
    if !only(bot) || has(bot, project) {
        return Ok(());
    }
    Err(outside(bot, &format!("{what} in {project}")))
}

/// Why `bot`, kept to its projects, cannot do `what`.
pub(crate) fn outside(bot: &Value, what: &str) -> Failure {
    let message = format!(
        "{} is kept to its projects ({}), so it cannot {what}. Only the person changes that, in its settings",
        bot["name"].as_str().unwrap_or_default(),
        of(bot).join(", ")
    );
    Failure::usage(message).with(json!({"projects": of(bot)}))
}

/// The bot whose session runs this mesa, when it is kept to its projects.
pub(crate) fn kept_caller(call: &Call) -> Result<Option<Value>, Failure> {
    if crate::profile::context::window_id().is_none() {
        return Ok(None);
    }
    let mut bots = store::list(call)?;
    bots.retain(only);
    if bots.is_empty() {
        return Ok(None);
    }
    let crew = Crew::load(call)?;
    let at = crew
        .caller_bot()
        .and_then(|own| store::position(&bots, own));
    Ok(at.map(|at| bots.swap_remove(at)))
}

/// Refuses the bot whose session runs this mesa as `keep` does.
pub(crate) fn keep_caller(call: &Call, project: &str, what: &str) -> Result<(), Failure> {
    match kept_caller(call)? {
        Some(bot) => keep(&bot, project, what),
        None => Ok(()),
    }
}

/// Refuses `rule`, one that asks `bot`, in a project that is none of its own. A review of the projects it
/// advises names none yet; each is checked when it runs.
pub(crate) fn keep_rule(bot: &Value, rule: &Value) -> Result<(), Failure> {
    if crate::bots::advisor::advises::review_rule(rule) {
        return Ok(());
    }
    keep(
        bot,
        rule["project"].as_str().unwrap_or_default(),
        "have a rule",
    )
}

/// The names of those of `rules` that no longer run, as `bot` is kept to its projects.
pub(crate) fn stopped(bot: &Value, rules: &[Value]) -> Vec<String> {
    let stopped = rules.iter().filter(|rule| keep_rule(bot, rule).is_err());
    stopped
        .filter_map(|rule| rule["name"].as_str().map(str::to_owned))
        .collect()
}

/// `names` as a sentence lists them.
pub(crate) fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [all @ .., last] => format!("{} and {last}", all.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_bot_is_refused_everywhere_but_in_its_projects() {
        let mut bot = json!({"name": "scout", "project": "lantern-cove", "otherProjects": ["tide-pool", "lantern-cove"]});
        settle(&mut bot);
        assert_eq!(of(&bot), ["lantern-cove", "tide-pool"]);
        assert!(keep(&bot, "lark-nest", "start a worker").is_ok());
        bot["onlyProjects"] = json!(true);
        assert!(keep(&bot, "tide-pool", "start a worker").is_ok());
        let refused = keep(&bot, "lark-nest", "start a worker").unwrap_err();
        assert!(
            refused
                .message
                .contains("cannot start a worker in lark-nest"),
            "{}",
            refused.message
        );
        assert!(keep(&bot, "General", "start a worker").is_err());
    }
}
