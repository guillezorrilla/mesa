//! One part of the library's text put in a bot on this Mac. Whatever runs arrives switched off.

use serde_json::{Value, json};

use crate::automations::rules;
use crate::bots::bot_file;
use crate::bots::note::{self, Change as NoteChange};
use crate::bots::{goals, note_text, set, store, transfer};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::bots::improve::{Here, Kind};
use crate::library::bots::link::Link;
use crate::library::bots::parts::{self, Parts};

/// `part` of the bot of `link` made what it is in `new`, for a caller that holds the bot's Home.
pub fn put(
    call: &Call,
    config: &Value,
    link: &mut Link,
    part: &str,
    new: &Parts,
) -> Result<(), Failure> {
    let bots = store::list(call)?;
    let bot = store::by_id(&bots, &json!(link.bot)).ok_or_else(|| store::unknown(&link.item))?;
    let name = bot["name"].as_str().unwrap_or_default();
    let here = Here::of(call, config, link, bot)?;
    let value = new.get(part);
    let set = |pairs: &[(&str, &str)]| set::changed_to(call, name, pairs, true).map(|_| ());
    let (kind, named) = part.split_once(':').unwrap_or((part, ""));
    match kind {
        "purpose" => set(&[("purpose", value.and_then(Value::as_str).unwrap_or_default())]),
        "runs-on" => {
            let given = |key: &str| value.and_then(|v| v[key].as_str()).unwrap_or_default();
            let mut pairs = parts::RUNS_ON
                .iter()
                .map(|key| (*key, given(key)))
                .collect::<Vec<_>>();
            // One that names no agent keeps the one it has.
            pairs.retain(|(key, value)| *key != "agent" || !value.is_empty());
            set(&pairs)
        }
        "skill" => {
            let skills = bot["skills"].as_array().into_iter().flatten();
            let mut skills: Vec<&str> = skills.filter_map(Value::as_str).collect();
            skills.retain(|s| *s != named);
            skills.extend(value.map(|_| named));
            set(&[("skills", &skills.join(","))])
        }
        "goals" => {
            let made = goals_with(bot, link.base.get("goals"), value)?;
            store::update(call, |bots| {
                let at = store::position(bots, name).ok_or_else(|| store::unknown(name))?;
                bots[at]["goals"] = json!(made);
                Ok(())
            })
        }
        "lessons" => lessons(call, config, name, (link.base.get(part), value)),
        "rule" | "check-in" | "prompt" => {
            let was = here.rule(link, part).cloned();
            let Some(value) = value else {
                return was.map_or(Ok(()), |was| rules::replaced(call, &was, &Value::Null));
            };
            let Some(was) = was else {
                let file = one_rule(kind, named, new);
                let (made, skipped) = transfer::rules_of(call, &file, bot)?;
                let Some(rule) = made.first() else {
                    return Err(Failure::usage(skipped.join("; ")));
                };
                rules::replaced(call, &Value::Null, rule)?;
                if kind == "rule" {
                    let local = rule["name"].as_str().unwrap_or_default();
                    link.rules.insert(named.into(), local.into());
                }
                return Ok(());
            };
            let mut next = was.clone();
            match kind {
                "prompt" => next["prompt"] = value.clone(),
                "check-in" => next["cron"] = value.clone(),
                _ => {
                    if let (Some(next), Some(value)) = (next.as_object_mut(), value.as_object()) {
                        parts::trigger_keys()
                            .iter()
                            .for_each(|key| drop(next.shift_remove(*key)));
                        next.extend(value.clone());
                    }
                    // A whole rule of the library's in place of the person's own.
                    if let Some(prompt) = new.get(&format!("prompt:{named}"))
                        && !link.base.contains_key(part)
                    {
                        next["prompt"] = prompt.clone();
                    }
                }
            }
            rules::replaced(call, &was, &rules::valid(call, &next)?)
        }
        _ => Err(Failure::usage(format!(
            "this Mesa does not know {named}: update Mesa, and look again"
        ))),
    }
}

/// A file with nothing but the new rule or check-in `name` of `new`.
fn one_rule(kind: &str, name: &str, new: &Parts) -> Value {
    let mut file = json!({"kind": bot_file::KIND, "rules": [], "checkIns": {}});
    parts::put(&mut file, &format!("{kind}:{name}"), new);
    file
}

/// The library's lessons in the bot's memory: the new ones added, and the ones it took out gone where the
/// memory still has them. Nothing else of the memory changes.
fn lessons(
    call: &Call,
    config: &Value,
    name: &str,
    (was, now): (Option<&Value>, Option<&Value>),
) -> Result<(), Failure> {
    let texts = |list: Option<&Value>| -> Vec<String> {
        let list = list.and_then(Value::as_array).into_iter().flatten();
        list.filter_map(Value::as_str)
            .map(|l| l.trim().to_owned())
            .collect()
    };
    let (was, now) = (texts(was), texts(now));
    let day = crate::shared::local_time::today();
    let of = NoteChange {
        bot: name,
        renamed: None,
        said: &format!("Took the library's lessons for bot {name}"),
    };
    let at = |body: &str, lesson: &str| {
        let is = |line: &&str| line.split_once(": ").map_or(*line, |(_, fact)| fact) == lesson;
        note_text::memory(body).iter().position(is)
    };
    note::change(call, config, &of, |body| {
        for gone in was.iter().filter(|lesson| !now.contains(lesson)) {
            if let Some(line) = at(body, gone) {
                note_text::remove_memory(body, line + 1);
            }
        }
        for new in now.iter().filter(|lesson| !was.contains(lesson)) {
            if at(body, new).is_none() {
                note_text::add_memory(body, &format!("{day}: {new}"));
            }
        }
        Ok(())
    })
    .map(|_| ())
}

/// What becomes of new goals: ones that would let a bot with nothing to work toward run wait, and ones
/// that would take its readings away are only offered.
pub fn goals_kind(bot: &Value, was: Option<&Value>, now: Option<&Value>) -> Kind {
    let Ok(next) = goals_with(bot, was, now) else {
        return Kind::Kept;
    };
    if !goals::any(bot) && goals::any(&json!({"goals": next})) {
        return Kind::Waits;
    }
    let read = |goals: &[Value]| -> Vec<Value> {
        let all = goals.iter().flat_map(goals::milestones);
        let read = all.filter(|m| m["readings"].as_array().is_some_and(|r| !r.is_empty()));
        read.map(|m| m["id"].clone()).collect()
    };
    let kept = read(&next);
    let mine = bot["goals"].as_array().map_or(&[][..], Vec::as_slice);
    match read(mine).iter().all(|id| kept.contains(id)) {
        true => Kind::Itself,
        false => Kind::Kept,
    }
}

fn state(item: &Value) -> &str {
    item["state"].as_str().unwrap_or("active")
}

fn named<'a>(items: &'a [Value], item: &Value) -> Option<&'a Value> {
    items.iter().find(|i| i["text"] == item["text"])
}

/// The state an item has after the library went from `was` to `now`: how far the bot got stays, unless
/// it is where the library had it.
fn stands(mine: Option<&Value>, was: Option<&Value>, now: &Value) -> String {
    let kept = mine
        .filter(|mine| was.is_none_or(|was| state(was) == state(now) || state(was) != state(mine)));
    state(kept.unwrap_or(now)).to_owned()
}

/// The goals of `bot` as the library has them `now`, each one that it has already with its id and readings.
fn goals_with(
    bot: &Value,
    was: Option<&Value>,
    now: Option<&Value>,
) -> Result<Vec<Value>, Failure> {
    let list = |v: Option<&Value>| v.and_then(Value::as_array).cloned().unwrap_or_default();
    let (was, now) = (list(was), list(now));
    let mine = bot["goals"].as_array().cloned().unwrap_or_default();
    let mut all = mine.clone();
    let mut kept = Vec::new();
    for goal in &now {
        let (old, before) = (named(&mine, goal), named(&was, goal));
        let id = match old {
            Some(old) => old["id"].clone(),
            None => goals::add(
                &mut all,
                goal["text"].as_str().unwrap_or_default(),
                "active",
            )?["id"]
                .clone(),
        };
        let id = id.as_str().unwrap_or_default().to_owned();
        let mut milestones = Vec::new();
        for m in goals::milestones(goal) {
            let mine = old.and_then(|old| named(goals::milestones(old), m));
            let state = stands(mine, before.and_then(|b| named(goals::milestones(b), m)), m);
            let mut fields = vec![("state", state.as_str()), ("target", "")];
            for key in ["text", "measure", "target"] {
                fields.extend(m[key].as_str().map(|value| (key, value)));
            }
            milestones.push(match mine {
                Some(mine) => {
                    let mut next = mine.clone();
                    goals::put(&mut next, &fields)?;
                    next
                }
                None => goals::add_milestone(&mut all, &id, &fields)?,
            });
        }
        kept.push((id, stands(old, before, goal), milestones));
    }
    kept.into_iter()
        .map(|(id, state, milestones)| {
            let mut goal = goals::goal(&mut all, &id)?.clone();
            goal["state"] = json!(state);
            goal["milestones"] = json!(milestones);
            Ok(goal)
        })
        .collect()
}
