//! What `mesa bots set` takes: each field of a bot, its value checked before anything is written,
//! and when a change of it takes effect.

use serde_json::{Value, json};

use crate::agents::permission_modes::{BOT_MODE_NAMES, DEFAULT_BOT_MODE, READ, rank};
use crate::bots::home::worktree::BRANCH_PREFIX;
use crate::bots::projects;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::js_trim;

/// When a change takes effect: at once, or in the bot's next Home session.
pub(crate) const NOW: &str = "now";
pub(crate) const NEXT: &str = "next-session";

/// Each field and when a change of it applies, in the order `mesa bots show` lists them.
const FIELDS: &[(&str, &str)] = &[
    ("name", NOW),
    ("avatar", NOW),
    ("purpose", NEXT),
    ("project", NEXT),
    ("otherProjects", NEXT),
    ("onlyProjects", NOW),
    ("agent", NEXT),
    ("model", NEXT),
    ("effort", NEXT),
    // Now where every running session takes it: command.rs says which keep theirs.
    ("permissionMode", NOW),
    ("usesWorkers", NEXT),
    ("workerModel", NOW),
    ("workerEffort", NOW),
    ("maxWorkers", NOW),
    ("skills", NEXT),
    ("branchPrefix", NEXT),
    ("budgetUsdPerWeek", NOW),
    ("staleDays", NOW),
    ("showInSessions", NOW),
    ("muted", NOW),
    ("notices", NOW),
    ("overview", NOW),
    ("passTo", NOW),
    ("advisor", NOW),
    ("advisorChecks", NOW),
    ("advisorMode", NEXT),
    ("advisorLines", NOW),
    ("advises", NOW),
    ("asks", NOW),
    ("asks.jira", NOW),
    ("asks.github", NOW),
    ("asks.clickup", NOW),
    ("asks.linear", NOW),
    ("asks.bitbucket", NOW),
    ("askers", NOW),
];
/// Fields a bot can be without: an empty value takes them away.
const OPTIONAL: &[&str] = &[
    "avatar",
    "project",
    "otherProjects",
    "onlyProjects",
    "model",
    "effort",
    "permissionMode",
    "usesWorkers",
    "workerModel",
    "workerEffort",
    "maxWorkers",
    "skills",
    "branchPrefix",
    "budgetUsdPerWeek",
    "staleDays",
    "showInSessions",
    "muted",
    "notices",
    "overview",
    "passTo",
    "advisor",
    "advisorChecks",
    "advisorLines",
    "advises",
];
/// More workers at once than this is a typing mistake.
const MAX_WORKERS: u64 = 100;
const MAX_STALE_DAYS: u64 = 365;

/// When a change of `key` applies.
pub(crate) fn applies(key: &str) -> &'static str {
    FIELDS
        .iter()
        .find(|(name, _)| *name == key)
        .map_or(NEXT, |(_, when)| when)
}

/// The fields and values of `mesa bots set`, each field once.
pub(crate) fn pairs(words: &[String]) -> Result<Vec<(&str, &str)>, Failure> {
    if words.is_empty() || !words.len().is_multiple_of(2) {
        let message =
            "give each field its value: mesa bots set <name> <key> <value> [<key> <value>...]";
        return Err(Failure::usage(message));
    }
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    for pair in words.chunks(2) {
        let key = pair[0].as_str();
        if !FIELDS.iter().any(|(name, _)| *name == key) {
            let names: Vec<&str> = FIELDS.iter().map(|(name, _)| *name).collect();
            let message = format!("a bot has no {key}; its fields are {}", names.join(", "));
            return Err(Failure::usage(message));
        }
        if pairs.iter().any(|(given, _)| *given == key) {
            return Err(Failure::usage(format!("{key} is given twice")));
        }
        pairs.push((key, &pair[1]));
    }
    Ok(pairs)
}

/// `text` put in the record `bot` as its `key`; the purpose is its note's (bots/note/mod.rs).
pub(crate) fn put(bot: &mut Value, key: &str, text: &str) -> Result<(), Failure> {
    let text = js_trim(text);
    let avatar = match key {
        "avatar" if !text.is_empty() => Some(crate::bots::record::avatar::checked(bot, text)?),
        _ => None,
    };
    let text = avatar.as_deref().unwrap_or(text);
    let Some(record) = bot.as_object_mut() else {
        return Ok(());
    };
    // Its worktree's branch was made from these two.
    if ["project", "branchPrefix"].contains(&key)
        && record.get(key).and_then(Value::as_str).unwrap_or_default() != text
    {
        record.shift_remove("branch");
    }
    if crate::bots::asks::settings::put(record, key, text)? {
        return Ok(());
    }
    if text.is_empty() && OPTIONAL.contains(&key) {
        record.shift_remove(key);
        return Ok(());
    }
    let value = match key {
        "name" if !crate::bots::store::is_name(text) => {
            let message = format!(
                "a bot's name is lowercase letters, digits and dashes, at most 40, such as scout, not {text}"
            );
            return Err(Failure::usage(message));
        }
        "agent" if !crate::profile::config::AGENTS.contains(&text) => {
            return Err(Failure::usage(format!(
                "a bot's agent is {}, not {text}",
                crate::profile::config::AGENTS.join(", ")
            )));
        }
        "permissionMode" if !BOT_MODE_NAMES.contains(&text) => {
            let message = format!(
                "permissionMode is {}, not {text}",
                BOT_MODE_NAMES.join(", ")
            );
            return Err(Failure::usage(message));
        }
        "maxWorkers" => match text.parse::<u64>() {
            Ok(limit) if limit <= MAX_WORKERS => json!(limit),
            _ => {
                let message = format!(
                    "maxWorkers is a whole number up to {MAX_WORKERS}, 0 for no limit, not {text}"
                );
                return Err(Failure::usage(message));
            }
        },
        "staleDays" => match text.parse::<u64>() {
            Ok(0) => {
                record.shift_remove(key);
                return Ok(());
            }
            Ok(days) if days <= MAX_STALE_DAYS => json!(days),
            _ => {
                let message = format!(
                    "staleDays is a whole number of days up to {MAX_STALE_DAYS}, 0 for never, not {text}"
                );
                return Err(Failure::usage(message));
            }
        },
        "advisorMode" if !crate::bots::advisor::mode::MODES.contains(&text) => {
            return Err(Failure::usage(
                "advisorMode takes questions, plans or lead on a session advisor",
            ));
        }
        "advisorLines" => match text.parse::<u64>() {
            Ok(lines) if lines > 0 => json!(lines),
            _ => {
                let message = format!(
                    "advisorLines is how many changed lines an advisor signs off by itself, such as 400, not {text}"
                );
                return Err(Failure::usage(message));
            }
        },
        "notices" => crate::notifications::muted::parsed(text)?,
        "advisorChecks" => json!(crate::bots::advisor::link::checks(text)?),
        "advises" | "otherProjects" => crate::bots::advisor::advises::parsed(text),
        "budgetUsdPerWeek" => match text.parse::<f64>() {
            Ok(usd) if usd.is_finite() && usd >= 0.0 => {
                crate::shared::formats::js_json::number(usd)
            }
            _ => {
                let message =
                    format!("budgetUsdPerWeek is dollars such as 5, 0 for no budget, not {text}");
                return Err(Failure::usage(message));
            }
        },
        // By name or id here; kept by id (bots/passes/mod.rs).
        "passTo" => text
            .split(',')
            .map(js_trim)
            .filter(|name| !name.is_empty())
            .collect(),
        "onlyProjects" | "showInSessions" | "muted" | "overview" | "usesWorkers" => match text {
            "true" => json!(true),
            "false" => json!(false),
            _ => {
                return Err(Failure::usage(format!(
                    "{key} is true or false, not {text}"
                )));
            }
        },
        "skills" => {
            let mut names: Vec<&str> = Vec::new();
            for name in text.split(',').map(js_trim).filter(|name| !name.is_empty()) {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            json!(names)
        }
        _ => json!(text),
    };
    record.insert(key.into(), value);
    Ok(())
}

/// `bot` with the settings it has when none was chosen.
pub(crate) fn settled(mut bot: Value) -> Value {
    let defaults = json!({
        "permissionMode": DEFAULT_BOT_MODE,
        "usesWorkers": true,
        "maxWorkers": 0,
        "skills": [],
        "branchPrefix": BRANCH_PREFIX,
        "budgetUsdPerWeek": 0,
        "staleDays": 0,
        "showInSessions": false,
        "muted": false,
        "notices": crate::notifications::muted::KINDS,
        "overview": false,
        "passTo": [],
        "goals": [],
    });
    for (key, value) in defaults.as_object().into_iter().flatten() {
        if bot.get(key).is_none() {
            bot[key] = value.clone();
        }
    }
    // What waits is `mesa bots show`'s to list (bots/home/held.rs).
    if let Some(at) = bot["paused"].get("at").cloned() {
        bot["paused"] = json!({"at": at});
    }
    // And what it waits for, bots/waits'.
    if let Some(bot) = bot.as_object_mut() {
        bot.shift_remove("waits");
    }
    bot["avatar"] = json!(crate::bots::record::avatar::of(&bot));
    bot
}

/// Whether `bot` leaves code work to workers, as it does until the person says otherwise.
pub(crate) fn uses_workers(bot: &Value) -> bool {
    bot["usesWorkers"] != false
}

/// The fields in which `next` lets the bot do more unasked than the person chose in `was`.
pub(crate) fn widened(was: &Value, next: &Value) -> Vec<&'static str> {
    let mut widened = Vec::new();
    if let Some(chosen) = was["permissionMode"].as_str() {
        let now = next["permissionMode"].as_str().unwrap_or(DEFAULT_BOT_MODE);
        // `edits` still asks before it answers in Slack, and `read` does not.
        if rank(now) > rank(chosen) || now == READ && chosen == "edits" {
            widened.push("permissionMode");
        }
    }
    if next["advisorMode"] == "lead" && was["advisorMode"] != "lead" {
        widened.push("advisorMode");
    }
    let limit = |bot: &Value| match bot["maxWorkers"].as_u64() {
        None | Some(0) => u64::MAX,
        Some(limit) => limit,
    };
    if limit(next) > limit(was) {
        widened.push("maxWorkers");
    }
    if projects::only(was) && !projects::only(next) {
        widened.push("onlyProjects");
    }
    widened
}

/// Whether the whole record `bot` can start its sessions: its project is registered, its agent
/// takes its and its workers' model and effort, its skills are in Mesa's or the company's library, and its branch
/// is one Git takes.
pub(crate) fn check(call: &Call, bot: &Value) -> Result<(), Failure> {
    projects::checked(call, bot)?;
    if bot.get("advisorMode").is_some() && bot.get("advisorLines").is_some() {
        return Err(Failure::usage(
            "an Advisor with a mode cannot sign off pull requests",
        ));
    }
    crate::bots::advisor::advises::checked(call, bot)?;
    let agent = bot["agent"].as_str().unwrap_or_default();
    for (model, effort) in [("model", "effort"), ("workerModel", "workerEffort")] {
        let (model, effort) = (bot[model].as_str(), bot[effort].as_str());
        if let Some(message) = crate::agents::command::session_model_refusal(agent, model, effort) {
            return Err(Failure::usage(message));
        }
    }
    let skills = bot["skills"].as_array().into_iter().flatten();
    for skill in skills.filter_map(Value::as_str) {
        if !crate::skills::service::usable(call, skill) {
            let message = format!("no skill {skill} in Mesa's library; see mesa skills list");
            return Err(Failure::usage(message));
        }
    }
    if bot.get("branchPrefix").is_some() {
        let branch = crate::bots::home::worktree::branch(bot);
        crate::git::command::checked_branch("/", &branch)
            .map_err(Failure::from)?
            .map_err(Failure::usage)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| (*w).to_owned()).collect()
    }

    #[test]
    fn reads_each_field_once_with_its_value() {
        let given = words(&["model", "sonnet", "purpose", "Watch"]);
        assert_eq!(
            pairs(&given).unwrap(),
            [("model", "sonnet"), ("purpose", "Watch")]
        );
        for wrong in [
            &[][..],
            &["model"],
            &["tide", "1"],
            &["model", "a", "model", "b"],
        ] {
            assert_eq!(pairs(&words(wrong)).unwrap_err().code, "usage", "{wrong:?}");
        }
    }

    #[test]
    fn says_what_lets_a_bot_do_more_than_the_person_chose() {
        let open = json!({});
        let chosen = json!({"permissionMode": "edits", "maxWorkers": 2});
        let wider = json!({"permissionMode": "trust", "maxWorkers": 3});
        assert_eq!(widened(&chosen, &wider), ["permissionMode", "maxWorkers"]);
        assert_eq!(widened(&chosen, &open), ["permissionMode", "maxWorkers"]);
        assert!(widened(&open, &chosen).is_empty() && widened(&wider, &chosen).is_empty());
        assert_eq!(
            widened(&chosen, &json!({"permissionMode": "ask", "maxWorkers": 0})),
            ["maxWorkers"]
        );
    }

    #[test]
    fn a_new_project_or_prefix_leaves_the_worktrees_branch() {
        let made = json!({"name": "scout", "project": "lantern-cove", "branch": "bot/scout"});
        for (key, value, kept) in [
            ("project", "lantern-cove", true),
            ("project", "tide-pool", false),
            ("branchPrefix", "crew/", false),
        ] {
            let mut bot = made.clone();
            put(&mut bot, key, value).unwrap();
            assert_eq!(bot.get("branch").is_some(), kept, "{key} {value}");
        }
    }

    #[test]
    fn an_empty_value_takes_an_optional_field_away_and_no_other() {
        let mut bot = json!({"name": "scout", "agent": "claude", "model": "sonnet"});
        put(&mut bot, "model", " ").unwrap();
        assert_eq!(bot, json!({"name": "scout", "agent": "claude"}));
        assert!(put(&mut bot, "name", "").is_err());
        assert!(put(&mut bot, "name", "Scout").is_err());
        assert!(put(&mut bot, "agent", "terminal").is_err());
    }
}
