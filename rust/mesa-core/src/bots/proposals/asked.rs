//! What `mesa bots propose` asks for, read from its words and checked as the change will be.

use serde_json::{Map, Value, json};

use crate::automations::rules;
use crate::bots::bot_file::only;
use crate::bots::goals::proactive;
use crate::bots::proposals::kinds::{GOAL, KINDS, MILESTONE, fields_of, held, name_of};
use crate::bots::record::create::{self, New};
use crate::bots::record::{fields, set};
use crate::bots::{goals, note, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

const MILESTONES: usize = 20;

/// What a proposal asks for: `from` as it is, `to` as it is to be, and whether that lets the bot do
/// more without asking.
pub(crate) struct Asked {
    pub from: Value,
    pub to: Value,
    pub widens: bool,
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
            return Err(Failure::usage(message));
        }
    };
    let from = match call.values.value("remove").filter(|_| kind == "rule") {
        Some(name) => held(call, bot, kind, &json!({"name": name}))?,
        None => held(call, bot, kind, &to)?,
    };
    if kind == "rule" && from.get("preset").is_some() {
        let message =
            "a Heartbeat or a check-in is changed with mesa bots propose heartbeat or check-ins";
        return Err(Failure::usage(message));
    }
    if from == to {
        return Err(Failure::usage(format!("{} has that already", name_of(bot))));
    }
    Ok(Asked { from, to, widens })
}

/// The one word of a kind that takes one.
fn word<'a>(words: &[&'a str], what: &str) -> Result<&'a str, Failure> {
    match words {
        [word] => Ok(word),
        _ => Err(Failure::usage(format!(
            "give {what}, in quotes when it has spaces"
        ))),
    }
}

/// The `keys` of `item`, with no id when it `is_new`: it gets one once it is applied.
fn proposed(item: &Value, keys: &[&str], is_new: bool) -> Value {
    let keys = keys.iter().copied().filter(|key| !is_new || *key != "id");
    only(item, &keys.collect::<Vec<_>>())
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
    let is_new = call.values.value("id").is_none();
    Ok(proposed(&changed, GOAL, is_new))
}

/// `<goal> '[{text, measure, target}, {id, state}]'`: new milestones, and changes of those with an id.
fn milestones(bot: &Value, words: &[&str]) -> Result<Value, Failure> {
    let wanted = "give the goal's id and its milestones: mesa bots propose milestones g1 '[{text: ..., measure: ..., target: ...}]'";
    let [of, definition] = words else {
        return Err(Failure::usage(wanted));
    };
    let given =
        crate::shared::formats::yaml::caught(definition).map_err(|_| Failure::usage(wanted))?;
    let given = given
        .as_array()
        .filter(|m| (1..=MILESTONES).contains(&m.len()));
    let given = given.ok_or_else(|| Failure::usage(format!("{wanted}, at most {MILESTONES}")))?;
    let mut copy = bot.clone();
    let mut asked = Vec::new();
    for item in given {
        let item = item.as_object().ok_or_else(|| Failure::usage(wanted))?;
        let mut fields = Vec::new();
        for (key, value) in item {
            if !MILESTONE.contains(&key.as_str()) {
                let message = format!("a milestone has {}, not {key}", MILESTONE.join(", "));
                return Err(Failure::usage(message));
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
        let milestone = goals::change(&mut copy, |goals| {
            let Some(id) = &id else {
                return goals::add_milestone(goals, of, &fields);
            };
            let one = std::slice::from_mut(goals::goal(goals, of)?);
            let milestone = goals::milestone(one, id)?;
            goals::put(milestone, &fields)?;
            Ok(milestone.clone())
        })?;
        asked.push(proposed(&milestone, MILESTONE, id.is_none()));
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
        return Err(Failure::usage(
            "a rule is {name: ..., when: ..., prompt: ...}",
        ));
    };
    for (key, own) in [("run", "ask"), ("bot", name_of(bot))] {
        let given = fields.entry(key).or_insert_with(|| json!(own));
        if given != own {
            let message = format!("a bot proposes only rules that ask itself: leave out {key}");
            return Err(Failure::usage(message));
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
            to.insert(
                key.into(),
                json!(crate::shared::formats::schema::js_trim(value)),
            );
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
