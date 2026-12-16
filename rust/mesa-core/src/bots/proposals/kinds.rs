//! The kinds of proposal: what each asks for (`asked`), what the record holds there now (`held`), and
//! the change itself (`put`), which an undo makes the other way round.

use serde_json::{Map, Value, json};

use crate::automations::rules;
use crate::bots::create::{self, New};
use crate::bots::crew::Crew;
use crate::bots::{fields, goals, note, proactive, remove, set, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

pub(crate) const KINDS: &[&str] = &[
    "goal",
    "milestones",
    "check-ins",
    "heartbeat",
    "model",
    "permission-mode",
    "skills",
    "rule",
    "rename",
    "new-bot",
];
/// What a goal and a milestone are, their milestones and readings aside.
const GOAL: &[&str] = &["id", "text", "state"];
const MILESTONE: &[&str] = &["id", "text", "measure", "target", "state"];
const MILESTONES: usize = 20;

/// What a proposal asks for: `from` as it is, `to` as it is to be, and whether that lets the bot do
/// more without asking.
pub(crate) struct Asked {
    pub from: Value,
    pub to: Value,
    pub widens: bool,
}

fn usage(message: impl Into<String>) -> Failure {
    Failure::new("usage", message)
}

/// The fields of `mesa bots set` a `kind` changes, the first the one its word is for.
fn fields_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "model" => &["model", "effort"],
        "permission-mode" => &["permissionMode"],
        "skills" => &["skills"],
        "rename" => &["name"],
        _ => &[],
    }
}

fn name_of(bot: &Value) -> &str {
    bot["name"].as_str().unwrap_or_default()
}

/// `keys` of `item`, those it has.
fn only(item: &Value, keys: &[&str]) -> Value {
    let kept = keys
        .iter()
        .filter_map(|key| Some(((*key).to_owned(), item.get(*key)?.clone())));
    Value::Object(kept.collect())
}

/// What `call`, a `mesa bots propose`, asks to change in `bot`, checked as the change will be.
pub(crate) fn asked(call: &Call, bot: &Value) -> Result<Asked, Failure> {
    let kind = call.arg("kind");
    let words: Vec<&str> = call.rest("words").iter().map(String::as_str).collect();
    let (to, widens) = match kind {
        "goal" => (goal(call, bot, &words)?, false),
        "milestones" => (milestones(bot, &words)?, false),
        "check-ins" | "heartbeat" => presets(call, bot, kind, &words)?,
        "rule" => rule(call, bot, &words)?,
        "new-bot" => (new_bot(call, &words)?, true),
        _ if KINDS.contains(&kind) => changed_fields(call, bot, kind, &words)?,
        _ => {
            let message = format!("a proposal is one of {}, not {kind}", KINDS.join(", "));
            return Err(usage(message));
        }
    };
    let from = match call.values.value("remove").filter(|_| kind == "rule") {
        Some(name) => held(call, bot, kind, &json!({"name": name}))?,
        None => held(call, bot, kind, &to)?,
    };
    if kind == "rule" && from.get("preset").is_some() {
        let message =
            "a Heartbeat or a check-in is changed with mesa bots propose heartbeat or check-ins";
        return Err(usage(message));
    }
    if from == to {
        return Err(usage(format!("{} has that already", name_of(bot))));
    }
    Ok(Asked { from, to, widens })
}

/// The one word of a kind that takes one.
fn word<'a>(words: &[&'a str], what: &str) -> Result<&'a str, Failure> {
    match words {
        [word] => Ok(word),
        _ => Err(usage(format!("give {what}, in quotes when it has spaces"))),
    }
}

fn goal(call: &Call, bot: &Value, words: &[&str]) -> Result<Value, Failure> {
    let state = call.values.value("state");
    let mut copy = bot.clone();
    let changed = goals::change(&mut copy, |goals| {
        let Some(id) = call.values.value("id") else {
            return goals::add(goals, word(words, "the goal")?, "active");
        };
        let goal = goals::goal(goals, id)?;
        let text = match words {
            [] => None,
            words => Some(("text", word(words, "the goal")?)),
        };
        let fields: Vec<_> = text
            .into_iter()
            .chain(state.map(|s| ("state", s)))
            .collect();
        goals::put(goal, &fields)?;
        Ok(goal.clone())
    })?;
    let mut goal = only(&changed, GOAL);
    if call.values.value("id").is_none()
        && let Some(goal) = goal.as_object_mut()
    {
        goal.shift_remove("id");
    }
    Ok(goal)
}

/// `<goal> '[{text, measure, target}, {id, state}]'`: new milestones, and changes of those with an id.
fn milestones(bot: &Value, words: &[&str]) -> Result<Value, Failure> {
    let wanted = "give the goal's id and its milestones: mesa bots propose milestones g1 '[{text: ..., measure: ..., target: ...}]'";
    let [of, definition] = words else {
        return Err(usage(wanted));
    };
    let given = crate::shared::yaml::caught(definition).map_err(|_| usage(wanted))?;
    let given = given
        .as_array()
        .filter(|m| (1..=MILESTONES).contains(&m.len()));
    let given = given.ok_or_else(|| usage(format!("{wanted}, at most {MILESTONES}")))?;
    let mut copy = bot.clone();
    let mut asked = Vec::new();
    for item in given {
        let item = item.as_object().ok_or_else(|| usage(wanted))?;
        let mut fields = Vec::new();
        for (key, value) in item {
            if !MILESTONE.contains(&key.as_str()) {
                let message = format!("a milestone has {}, not {key}", MILESTONE.join(", "));
                return Err(usage(message));
            }
            // A target such as 0 reads as a number.
            let text = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            fields.push((key.as_str(), text));
        }
        let id = fields
            .iter()
            .find(|(key, _)| *key == "id")
            .map(|(_, id)| id.clone());
        let fields: Vec<(&str, &str)> = fields
            .iter()
            .filter(|(key, _)| *key != "id")
            .map(|(key, text)| (*key, text.as_str()))
            .collect();
        let mut milestone = goals::change(&mut copy, |goals| {
            let Some(id) = &id else {
                return goals::add_milestone(goals, of, &fields);
            };
            let one = std::slice::from_mut(goals::goal(goals, of)?);
            let milestone = goals::milestone(one, id)?;
            goals::put(milestone, &fields)?;
            Ok(milestone.clone())
        })?;
        milestone = only(&milestone, MILESTONE);
        if id.is_none()
            && let Some(milestone) = milestone.as_object_mut()
        {
            milestone.shift_remove("id");
        }
        asked.push(milestone);
    }
    Ok(json!({"goal": of, "milestones": asked}))
}

/// The Heartbeat or the check-ins as asked; one that comes on wakes the bot unasked, so it widens.
fn presets(call: &Call, bot: &Value, kind: &str, words: &[&str]) -> Result<(Value, bool), Failure> {
    let on = !call.values.given("switched-off");
    let chosen = if kind == "heartbeat" {
        proactive::heartbeat_choice(call, bot, word(words, "on or off")?, on)?
    } else {
        proactive::checkin_choices(call, on)?
    };
    if proactive::any_on(&chosen) {
        goals::needed(bot)?;
    }
    let now = proactive::choices(call, bot, chosen.keys().map(String::as_str))?;
    let widens = chosen
        .iter()
        .any(|(preset, choice)| choice["on"] == true && now[preset] != *choice);
    Ok((Value::Object(chosen), widens))
}

/// A rule of the bot's own: a new one, or a change of the one that has its name.
fn rule(call: &Call, bot: &Value, words: &[&str]) -> Result<(Value, bool), Failure> {
    if call.values.given("remove") {
        return Ok((Value::Null, false));
    }
    let mut input = rules::definition(word(words, "the rule as mesa automations add takes it")?)?;
    let Some(fields) = input.as_object_mut() else {
        return Err(usage("a rule is {name: ..., when: ..., prompt: ...}"));
    };
    for (key, own) in [("run", "ask"), ("bot", name_of(bot))] {
        let given = fields.entry(key).or_insert_with(|| json!(own));
        if given != own {
            let message = format!("a bot proposes only rules that ask itself: leave out {key}");
            return Err(usage(message));
        }
    }
    Ok((rules::checked(call, input)?, true))
}

fn new_bot(call: &Call, words: &[&str]) -> Result<Value, Failure> {
    let name = match words {
        [] => None,
        words => Some(word(words, "the bot's name")?),
    };
    let new = New::given(call, name);
    let config = crate::profile::config::opened(call)?;
    let made = create::record(call, &config, &new, &store::list(call)?)?;
    if let Some(purpose) = new.purpose {
        note::checked_purpose(&config, purpose)?;
    }
    let mut to = Map::from_iter([("name".to_owned(), made["name"].clone())]);
    for (key, value) in [("goal", new.goal), ("purpose", new.purpose)] {
        if let Some(value) = value {
            to.insert(key.into(), json!(crate::shared::schema::js_trim(value)));
        }
    }
    for (key, _) in &new.fields {
        to.insert((*key).into(), made[*key].clone());
    }
    Ok(Value::Object(to))
}

fn changed_fields(
    call: &Call,
    bot: &Value,
    kind: &str,
    words: &[&str],
) -> Result<(Value, bool), Failure> {
    let keys = fields_of(kind);
    let mut pairs = vec![(keys[0], word(words, "the new value")?)];
    if let Some(effort) = call.values.value("effort").filter(|_| kind == "model") {
        pairs.push(("effort", effort));
    }
    let (_, next) = set::changed(call, &store::list(call)?, name_of(bot), &pairs)?;
    if kind == "rename" && next["name"] != bot["name"] {
        let config = crate::profile::config::opened(call)?;
        note::refuse_taken(&config, name_of(&next))?;
    }
    let to = pairs.iter().map(|(key, _)| {
        (
            (*key).to_owned(),
            next.get(*key).cloned().unwrap_or_default(),
        )
    });
    let widens = !fields::widened(bot, &next).is_empty();
    Ok((Value::Object(to.collect()), widens))
}

/// What `bot` holds now where `value`, one of a proposal of `kind`, goes: null for nothing.
pub(crate) fn held(call: &Call, bot: &Value, kind: &str, value: &Value) -> Result<Value, Failure> {
    let find = |items: &Value, id: &Value| {
        let items = items.as_array().into_iter().flatten();
        items
            .filter(|_| id.is_string())
            .find(|i| i["id"] == *id)
            .cloned()
    };
    Ok(match kind {
        "goal" => find(&bot["goals"], &value["id"]).map_or(Value::Null, |goal| only(&goal, GOAL)),
        "milestones" => {
            let Some(goal) = find(&bot["goals"], &value["goal"]) else {
                return Ok(Value::Null);
            };
            let asked = value["milestones"].as_array().into_iter().flatten();
            let now: Vec<Value> = asked
                .filter_map(|m| find(&goal["milestones"], &m["id"]))
                .map(|m| only(&m, MILESTONE))
                .collect();
            json!({"goal": value["goal"], "milestones": now})
        }
        "check-ins" | "heartbeat" => {
            let presets = value.as_object().into_iter().flatten();
            let presets = presets.map(|(preset, _)| preset.as_str());
            Value::Object(proactive::choices(call, bot, presets)?)
        }
        "rule" => {
            let mut own = rules::of_bot(call, name_of(bot))?;
            let at = rules::position(&own, value["name"].as_str().unwrap_or_default());
            at.map_or(Value::Null, |at| own.swap_remove(at))
        }
        "new-bot" => {
            let Some(made) = store::list(call)?
                .into_iter()
                .find(|b| b["id"] == value["id"])
            else {
                return Ok(Value::Null);
            };
            new_bot_held(call, &made, value)?
        }
        _ => {
            let keys = value.as_object().into_iter().flatten();
            let now = keys.map(|(key, _)| (key.clone(), bot.get(key).cloned().unwrap_or_default()));
            Value::Object(now.collect())
        }
    })
}

/// The bot `made` from the proposed `value`, as `value` says it.
fn new_bot_held(call: &Call, made: &Value, value: &Value) -> Result<Value, Failure> {
    let config = crate::profile::config::opened(call)?;
    let keys = value.as_object().into_iter().flatten();
    let mut now = Map::new();
    for (key, _) in keys {
        let held = match key.as_str() {
            "purpose" => json!(note::purpose(&note::body(&config, name_of(made))?)),
            "goal" => match made["goals"].as_array().map(Vec::as_slice) {
                Some([only]) if goals::milestones(only).is_empty() => only["text"].clone(),
                _ => Value::Null,
            },
            key => made.get(key).cloned().unwrap_or_default(),
        };
        now.insert(key.clone(), held);
    }
    Ok(Value::Object(now))
}

/// `value` put in `bot` in the place of `was`, which it holds now; null takes `was` away. The value
/// as it is held then, with the ids it was given. For a caller that holds the bot's Home.
pub(crate) fn put(
    call: &Call,
    bot: &Value,
    kind: &str,
    was: &Value,
    value: &Value,
) -> Result<Value, Failure> {
    let on_record = |change: &dyn Fn(&mut Vec<Value>) -> Result<Value, Failure>| {
        store::update(call, |bots| {
            let name = name_of(bot);
            let at = store::position(bots, name).ok_or_else(|| store::unknown(name))?;
            goals::change(&mut bots[at], change)
        })
    };
    match kind {
        "goal" => on_record(&|goals| put_goal(goals, was, value)),
        "milestones" => on_record(&|goals| put_milestones(goals, was, value)),
        "check-ins" | "heartbeat" => {
            let choices = value.as_object().cloned().unwrap_or_default();
            proactive::put(call, bot, &choices)?;
            Ok(value.clone())
        }
        "rule" => {
            rules::replaced(call, was, value)?;
            Ok(value.clone())
        }
        "new-bot" => put_new_bot(call, was, value),
        _ => {
            let words: Vec<(&str, String)> = value
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, value)| (key.as_str(), as_word(value)))
                .collect();
            let pairs: Vec<(&str, &str)> = words.iter().map(|(k, v)| (*k, v.as_str())).collect();
            // The person has agreed to what it widens.
            set::changed_to(call, name_of(bot), &pairs, true)?;
            Ok(value.clone())
        }
    }
}

/// A field's value as `mesa bots set` takes it: empty for none.
fn as_word(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => {
            let items: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
            items.join(",")
        }
        _ => String::new(),
    }
}

/// The text fields of `item`, all that `keys` name: an empty one for what it lacks.
fn texts<'a>(item: &'a Value, keys: &[&'static str]) -> Vec<(&'static str, &'a str)> {
    let keys = keys.iter().filter(|key| **key != "id");
    keys.map(|key| (*key, item[*key].as_str().unwrap_or_default()))
        .collect()
}

fn put_goal(goals: &mut Vec<Value>, was: &Value, value: &Value) -> Result<Value, Failure> {
    let id = was["id"].as_str().unwrap_or_default();
    if value.is_null() {
        if !goals::milestones(goals::goal(goals, id)?).is_empty() {
            let message = format!(
                "goal {id} has milestones now: take it away with mesa bots goals remove if you mean it"
            );
            return Err(usage(message));
        }
        goals::remove(goals, id);
        return Ok(Value::Null);
    }
    if was.is_null() {
        let text = value["text"].as_str().unwrap_or_default();
        let added = goals::add(goals, text, "active")?;
        return Ok(only(&added, GOAL));
    }
    let goal = goals::goal(goals, id)?;
    goals::put(goal, &texts(value, GOAL))?;
    Ok(only(goal, GOAL))
}

fn put_milestones(goals: &mut Vec<Value>, was: &Value, value: &Value) -> Result<Value, Failure> {
    let of = value["goal"].as_str().unwrap_or_default();
    let listed = |side: &Value| side["milestones"].as_array().cloned().unwrap_or_default();
    let (before, after) = (listed(was), listed(value));
    for gone in before
        .iter()
        .filter(|b| !after.iter().any(|a| a["id"] == b["id"]))
    {
        let id = gone["id"].as_str().unwrap_or_default();
        let readings = &goals::milestone(goals, id)?["readings"];
        if readings.as_array().is_some_and(|r| !r.is_empty()) {
            let message = format!(
                "milestone {id} has readings now: take it away with mesa bots milestones remove if you mean it"
            );
            return Err(usage(message));
        }
        goals::remove(goals, id);
    }
    let mut now = Vec::new();
    for milestone in &after {
        let fields = texts(milestone, MILESTONE);
        let held = match milestone["id"].as_str() {
            Some(id) => {
                let held = goals::milestone(goals, id)?;
                goals::put(held, &fields)?;
                held.clone()
            }
            None => goals::add_milestone(goals, of, &fields)?,
        };
        now.push(only(&held, MILESTONE));
    }
    Ok(json!({"goal": of, "milestones": now}))
}

fn put_new_bot(call: &Call, was: &Value, value: &Value) -> Result<Value, Failure> {
    if value.is_null() {
        let name = was["name"].as_str().unwrap_or_default();
        if !Crew::load(call)?.live(name).is_empty() {
            let message = format!(
                "{name} has sessions that have not ended: take it away with mesa bots remove {name} --stop if you mean it"
            );
            return Err(usage(message));
        }
        remove::removed(call, &store::get(call, name)?, false)?;
        return Ok(Value::Null);
    }
    let text = |key: &str| value[key].as_str();
    let others = value
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, v)| {
            let own = ["name", "goal", "purpose", "id"].contains(&key.as_str());
            Some((key.as_str(), v.as_str().filter(|_| !own)?))
        });
    let new = New {
        name: text("name"),
        goal: text("goal"),
        purpose: text("purpose"),
        fields: others.collect(),
    };
    let config = crate::profile::config::opened(call)?;
    let (bot, _, _) = create::made(call, &config, &new, |_, _| {})?;
    let mut held = value.clone();
    held["id"] = bot["id"].clone();
    Ok(held)
}

/// A proposal in a few words, for its card's title and its bot's report.
pub(crate) fn summary(proposal: &Value) -> String {
    let kind = proposal["kind"].as_str().unwrap_or_default();
    let (from, to) = (&proposal["from"], &proposal["to"]);
    let text = |item: &Value, key: &str| item[key].as_str().unwrap_or_default().to_owned();
    match kind {
        "goal" => {
            let state = match text(to, "state") {
                state if from["state"] == state.as_str() || from.is_null() => String::new(),
                state => format!(" ({state})"),
            };
            format!("goal: {}{state}", text(to, "text"))
        }
        "milestones" => {
            let items = to["milestones"].as_array().into_iter().flatten();
            let names: Vec<String> = items.map(|m| text(m, "text")).collect();
            format!("milestones of {}: {}", text(to, "goal"), names.join("; "))
        }
        "check-ins" | "heartbeat" => {
            let items = to.as_object().into_iter().flatten();
            let items: Vec<String> = items
                .map(|(preset, choice)| {
                    let when = choice["every"].as_str().or(choice["weekday"].as_str());
                    let on = if choice["on"] == true { "on" } else { "off" };
                    format!(
                        "{preset} {on}{}",
                        when.map_or(String::new(), |w| format!(" ({w})"))
                    )
                })
                .collect();
            items.join(", ")
        }
        "rule" if to.is_null() => format!("remove the rule {}", text(from, "name")),
        "rule" => format!("rule {}: {}", text(to, "name"), text(to, "prompt")),
        "new-bot" => format!("new bot {}", text(to, "name")),
        _ => {
            let said = |value: &Value| match as_word(value) {
                none if none.is_empty() => "default".to_owned(),
                word => word,
            };
            let items = to.as_object().into_iter().flatten();
            let items: Vec<String> = items
                .map(|(key, value)| format!("{key}: {} to {}", said(&from[key]), said(value)))
                .collect();
            items.join(", ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestones_are_added_changed_and_taken_back() {
        let mut goals = Vec::new();
        let none = put_goal(&mut goals, &Value::Null, &json!({"text": "Steady"})).unwrap();
        assert_eq!(
            none,
            json!({"id": "g1", "text": "Steady", "state": "active"})
        );
        let was = json!({"goal": "g1", "milestones": []});
        let new = json!({"text": "No flaky", "measure": "flaky a week", "target": "0", "state": "active"});
        let held = put_milestones(
            &mut goals,
            &was,
            &json!({"goal": "g1", "milestones": [new]}),
        )
        .unwrap();
        assert_eq!(held["milestones"][0]["id"], "m1");
        assert!(put_goal(&mut goals, &none, &Value::Null).is_err());

        let mut paused = held.clone();
        paused["milestones"][0]["state"] = json!("paused");
        if let Some(milestone) = paused["milestones"][0].as_object_mut() {
            milestone.shift_remove("target");
        }
        assert_eq!(put_milestones(&mut goals, &held, &paused).unwrap(), paused);
        assert_eq!(put_milestones(&mut goals, &paused, &held).unwrap(), held);

        goals::read(&mut goals, "m1", "4", None).unwrap();
        assert!(put_milestones(&mut goals, &held, &was).is_err());
        goals[0]["milestones"][0]["readings"] = json!([]);
        assert_eq!(put_milestones(&mut goals, &held, &was).unwrap(), was);
        assert_eq!(
            put_goal(&mut goals, &none, &Value::Null).unwrap(),
            Value::Null
        );
        assert!(goals.is_empty());
    }

    #[test]
    fn says_a_proposal_in_a_few_words() {
        for (proposal, said) in [
            (
                json!({"kind": "model", "from": {"model": null}, "to": {"model": "opus"}}),
                "model: default to opus",
            ),
            (
                json!({"kind": "check-ins", "to": {"daily": {"on": false}, "weekly": {"on": true, "weekday": "monday"}}}),
                "daily off, weekly on (monday)",
            ),
            (
                json!({"kind": "goal", "from": {"text": "Rest", "state": "active"}, "to": {"text": "Rest", "state": "done"}}),
                "goal: Rest (done)",
            ),
            (
                json!({"kind": "rule", "from": {"name": "tides"}, "to": null}),
                "remove the rule tides",
            ),
        ] {
            assert_eq!(summary(&proposal), said);
        }
    }
}
