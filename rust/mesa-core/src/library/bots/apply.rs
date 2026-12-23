//! One part of the library's text put in a bot on this Mac. Whatever runs arrives switched off.

use serde_json::{Value, json};

use crate::automations::rules;
use crate::bots::note::{self, Change as NoteChange};
use crate::bots::record::set;
use crate::bots::{bot_file, store, transfer};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::library::bots::goals;
use crate::library::bots::improve::Here;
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
            let made = goals::merged(bot, link.base.get("goals"), value)?;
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
            if kind != "prompt" && !link.base.contains_key(part) {
                // New from the library, in place of the person's own of that name.
                next["enabled"] = json!(false);
            }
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
// shortcut: a fact the person had noted word for word goes with the library's, until a line says whose it is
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
    let of = NoteChange {
        bot: name,
        renamed: None,
        said: &format!("Took the library's lessons for bot {name}"),
    };
    let at = |body: &str, lesson: &str| {
        let is = |line: &&str| note::text::fact(line) == lesson;
        note::text::memory(body).iter().position(is)
    };
    note::change(call, config, &of, |body| {
        for gone in was.iter().filter(|lesson| !now.contains(lesson)) {
            if let Some(line) = at(body, gone) {
                note::text::remove_memory(body, line + 1);
            }
        }
        for new in now.iter().filter(|lesson| !was.contains(lesson)) {
            if at(body, new).is_none() {
                note::text::add_memory(body, &note::text::dated(new));
            }
        }
        Ok(())
    })
    .map(|_| ())
}
