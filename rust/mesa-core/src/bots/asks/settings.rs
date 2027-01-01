//! Where a bot can be asked and by whom, as `mesa bots set` keeps it on the bot's record, and the
//! rules the scheduler runs it by.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::bots::asks::seen::Keys;
use crate::bots::projects;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::js_trim;
use crate::tickets::remarks::Person;

/// Every place a bot can be asked in, and its name. GitHub is both its issues and its pull requests.
pub(crate) const PLACES: &[(&str, &str)] = &[
    ("jira", "Jira"),
    ("github", "GitHub"),
    ("clickup", "ClickUp"),
    ("linear", "Linear"),
    ("bitbucket", "Bitbucket"),
];
/// What `asksOff` holds when asks are off everywhere, and each place they can be off in.
pub(crate) const OFF: &[&str] = &["all", "jira", "github", "clickup", "linear", "bitbucket"];
/// The asker that stands for whoever tags a ClickUp task, as ClickUp does not say who did.
pub(crate) const TAGS: &str = "clickup:tags";
const MAX_ASKERS: usize = 50;

pub(crate) fn name_of(place: &str) -> &'static str {
    PLACES
        .iter()
        .find(|(id, _)| *id == place)
        .map_or("", |(_, name)| name)
}

/// What `key` of `mesa bots set` turns on and off: `asks`, or `asks.<place>`.
fn switched(key: &str) -> Option<&str> {
    match key.strip_prefix("asks")? {
        "" => Some("all"),
        place => place.strip_prefix('.'),
    }
}

/// `text` put in `record` as its `key`, when that is one of a bot's asks.
pub(crate) fn put(record: &mut Map<String, Value>, key: &str, text: &str) -> Result<bool, Failure> {
    if key == "askers" {
        let askers = askers(text)?;
        if askers.is_empty() {
            record.shift_remove(key);
        } else {
            record.insert(key.into(), json!(askers));
        }
        return Ok(true);
    }
    let Some(what) = switched(key) else {
        return Ok(false);
    };
    let mut off: Vec<Value> = record
        .get("asksOff")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    off.retain(|place| place != what);
    match text {
        "on" => {}
        "off" => off.push(json!(what)),
        _ => {
            let message = format!("{key} is on or off, not {text}");
            return Err(Failure::usage(message));
        }
    }
    if off.is_empty() {
        record.shift_remove("asksOff");
    } else {
        record.insert("asksOff".into(), json!(off));
    }
    Ok(true)
}

/// The askers of `text`, each once.
fn askers(text: &str) -> Result<Vec<&str>, Failure> {
    let mut askers: Vec<&str> = Vec::new();
    for asker in text.split(',').map(js_trim).filter(|a| !a.is_empty()) {
        let (_, login) = split(asker);
        if login.is_empty() || login.starts_with('@') || login.contains(char::is_whitespace) {
            let message = format!(
                "an asker is a login, an email or an account id, such as github:pebble, not {asker}"
            );
            return Err(Failure::usage(message));
        }
        if !askers.iter().any(|a| a.eq_ignore_ascii_case(asker)) {
            askers.push(asker);
        }
    }
    if askers.len() > MAX_ASKERS {
        return Err(Failure::usage(format!(
            "a bot has at most {MAX_ASKERS} askers"
        )));
    }
    Ok(askers)
}

/// An asker's place, none for one of every place, and its login. Jira's account ids have a colon too.
fn split(asker: &str) -> (Option<&str>, &str) {
    match asker.split_once(':') {
        Some((place, login)) if PLACES.iter().any(|(id, _)| *id == place) => (Some(place), login),
        _ => (None, asker),
    }
}

/// The askers of `bot` that count in `place`.
pub(crate) fn askers_in<'a>(bot: &'a Value, place: &str) -> Vec<&'a str> {
    let all = bot["askers"].as_array().into_iter().flatten();
    all.filter_map(Value::as_str)
        .filter(|asker| split(asker).0.is_none_or(|of| of == place))
        .collect()
}

/// Whether `bot` can be asked in `place`, or anywhere at all for `all`.
pub(crate) fn is_on(bot: &Value, place: &str) -> bool {
    let off = bot["asksOff"].as_array();
    !off.is_some_and(|off| off.iter().any(|o| o == "all" || o == place))
}

/// Whether `by` may ask `bot` in `place`; none is someone the provider does not name.
pub(crate) fn may_ask(bot: &Value, place: &str, by: Option<&Person>) -> bool {
    let askers = askers_in(bot, place);
    let Some(by) = by else {
        return place == "clickup" && askers.contains(&TAGS);
    };
    let named = |asker: &&str| {
        let login = split(asker).1;
        **asker != *TAGS && by.handles.iter().any(|h| h.eq_ignore_ascii_case(login))
    };
    by.mine || askers.iter().any(named)
}

/// The rules the scheduler runs the asks of `bot` by, one for each of its projects and never in the
/// rules file: none for a bot with no project, or whose asks are off.
pub(crate) fn rules(bot: &Value) -> Vec<Value> {
    let name = bot["name"].as_str().unwrap_or_default();
    let projects = projects::of(bot).into_iter();
    projects
        .filter(|_| is_on(bot, "all"))
        .map(|project| {
            json!({"name": format!("{name} asks"), "project": project, "enabled": true, "when": "asked",
                "run": "ask", "bot": name, "prompt": "Do what you are asked.", "guardrail": "allow"})
        })
        .collect()
}

/// What was said while `bot` could not be asked is not for it: after `changed`, the fields set on what
/// it `was`, each place that turned on or moved, and each other project it got, starts again from now.
pub(crate) fn start_again(
    call: &Call,
    was: &Value,
    bot: &Value,
    changed: &[&str],
) -> Result<(), Failure> {
    let again = |place: &str| {
        changed.contains(&"project")
            || changed
                .iter()
                .filter_map(|key| switched(key))
                .any(|what| what == "all" || what == place)
    };
    let places = PLACES.iter().filter(|(place, _)| again(place));
    let keys = places.map(|(place, _)| Keys::of(bot, place, None).prefix().to_owned());
    let mut keys: Vec<String> = keys.collect();
    let (had, has) = (projects::others(was), projects::others(bot));
    for project in has.iter().filter(|project| !had.contains(project)) {
        let own = |(place, _): &(&str, &str)| Keys::of(bot, place, Some(project)).own().to_owned();
        keys.extend(PLACES.iter().map(own));
    }
    let file = crate::profile::context::path_of(call, "automationState");
    let file = Path::new(&file);
    if keys.is_empty() || !file.exists() {
        return Ok(());
    }
    crate::automations::scheduler::update_runs(file, |ledger| {
        if let Some(seen) = ledger
            .get_mut("observations")
            .and_then(Value::as_object_mut)
        {
            seen.retain(|k, _| !keys.iter().any(|key| k.starts_with(key)));
        }
    })
    .ok_or_else(|| crate::automations::scheduler::refusal(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(handle: &str) -> Person {
        Person {
            mine: false,
            name: "rowan".into(),
            handles: vec![handle.to_owned()],
        }
    }

    #[test]
    fn switches_asks_everywhere_or_in_one_place() {
        let mut bot = json!({"name": "scout", "project": "lantern-cove"});
        let mut set = |key: &str, value: &str| {
            assert!(put(bot.as_object_mut().unwrap(), key, value).unwrap());
            (
                is_on(&bot, "all"),
                is_on(&bot, "jira"),
                is_on(&bot, "github"),
            )
        };
        assert_eq!(set("asks.jira", "off"), (true, false, true));
        assert_eq!(set("asks", "off"), (false, false, false));
        assert_eq!(set("asks", "on"), (true, false, true));
        assert_eq!(set("asks.jira", "on"), (true, true, true));
        assert_eq!(bot.get("asksOff"), None);
        let record = bot.as_object_mut().unwrap();
        assert!(put(record, "asks", "maybe").is_err());
        assert!(!put(record, "model", "on").unwrap());
        assert_eq!(rules(&bot).len(), 1);
    }

    #[test]
    fn an_asker_counts_where_it_is_named_and_never_by_the_name_people_read() {
        let mut bot = json!({});
        let record = bot.as_object_mut().unwrap();
        for wrong in ["@pebble", "github:", "the crew"] {
            assert!(put(record, "askers", wrong).is_err(), "{wrong}");
        }
        put(record, "askers", "github:Pebble, 712020:ab, github:pebble").unwrap();
        assert_eq!(bot["askers"], json!(["github:Pebble", "712020:ab"]));
        assert!(may_ask(&bot, "github", Some(&person("pebble"))));
        assert!(!may_ask(&bot, "linear", Some(&person("pebble"))));
        assert!(may_ask(&bot, "jira", Some(&person("712020:ab"))));
        assert!(!may_ask(&bot, "github", Some(&person("rowan"))));
        assert!(!may_ask(&bot, "clickup", None));
        let bot = json!({"askers": ["clickup:tags"]});
        assert!(may_ask(&bot, "clickup", None));
        assert!(!may_ask(&bot, "clickup", Some(&person("tags"))));
        assert!(!may_ask(&bot, "jira", None));
    }
}
