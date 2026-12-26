//! The profile's `bot-suggestions.yaml`: each suggestion and what the person made of it.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::bots::suggest::idea::{alike, said};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::schema::*;
use crate::shared::formats::yaml_list;

const HEADER: &str = "Bots suggested from your sessions: see mesa bots suggest --dry-run.";
/// How long one that was dismissed stays away.
const AWAY_DAYS: i64 = 90;

fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("bot-suggestions.yaml")
}

fn schema() -> S {
    let mut fields = vec![("id", text())];
    fields.extend(said());
    fields.extend([
        ("since", Time),
        ("project", opt(text())),
        ("template", opt(text())),
        ("when", text()),
        ("cron", opt(text())),
        ("pr", opt(text())),
        // The newest is kept as `replaced` when a later run leaves it out, so its id is never reused.
        ("state", Enum(&["new", "dismissed", "created", "replaced"])),
        ("at", Time),
        ("answeredAt", opt(Time)),
        // The id of the bot it became.
        ("bot", opt(text())),
    ]);
    list(obj(fields))
}

/// Those the person has not answered.
pub(super) fn open(call: &Call) -> Result<Vec<Value>, Failure> {
    let mut all = yaml_list::read(&file(call), &schema())?;
    all.retain(|idea| idea["state"] == "new");
    Ok(all)
}

pub(super) fn get(call: &Call, id: &str) -> Result<Value, Failure> {
    let found = open(call)?.into_iter().find(|idea| idea["id"] == id);
    found.ok_or_else(|| {
        let message = format!("no suggestion {id} waits; see mesa bots suggest --dry-run");
        Failure::new("not_found", message)
    })
}

fn about(idea: &Value) -> String {
    let text = |key: &str| idea[key].as_str().unwrap_or_default();
    format!("{} {}", text("purpose"), text("goal"))
}

/// Whether `a` and `b` suggest one bot.
fn same(a: &Value, b: &Value) -> bool {
    let one = a.get("template").is_some()
        && a.get("template") == b.get("template")
        && a.get("project") == b.get("project");
    one || alike(&about(a), &about(b))
}

/// `ideas` kept in the place of those nobody answered, of `project` alone when the run was about it, but
/// for what was dismissed in the last 90 days.
pub(super) fn replace(
    call: &Call,
    project: Option<&str>,
    ideas: Vec<Value>,
) -> Result<(), Failure> {
    let now = crate::shared::state::now_ms();
    yaml_list::update(&file(call), &schema(), HEADER, |all| {
        let mut number = yaml_list::next_number(all, 'b');
        let newest = json!(format!("b{}", number - 1));
        let newest = all.iter().find(|idea| idea["id"] == newest).cloned();
        let away = |idea: &Value| {
            let at = idea["answeredAt"].as_str().and_then(iso_ms);
            at.is_some_and(|at| now - at < AWAY_DAYS * 24 * 3_600_000)
        };
        let elsewhere = |idea: &Value| project.is_some_and(|project| idea["project"] != project);
        // The rest has nothing more to say.
        all.retain(|idea| match idea["state"] == "new" {
            true => elsewhere(idea),
            false => away(idea),
        });
        for mut idea in ideas {
            let dismissed = all.iter().filter(|old| old["state"] == "dismissed");
            if dismissed.into_iter().any(|old| same(old, &idea)) {
                continue;
            }
            idea["id"] = json!(format!("b{number}"));
            number += 1;
            idea["state"] = json!("new");
            idea["at"] = json!(crate::shared::state::iso(now));
            all.push(idea);
        }
        if let Some(mut newest) = newest.filter(|_| yaml_list::next_number(all, 'b') < number) {
            newest["state"] = json!("replaced");
            all.push(newest);
        }
        Ok(())
    })
}

/// The suggestion `id` answered: `created` as `bot`, or `dismissed`.
pub(super) fn answer(call: &Call, id: &str, bot: Option<&Value>) -> Result<(), Failure> {
    yaml_list::update(&file(call), &schema(), HEADER, |all| {
        for idea in all.iter_mut().filter(|idea| idea["id"] == id) {
            idea["state"] = json!(if bot.is_some() {
                "created"
            } else {
                "dismissed"
            });
            idea["answeredAt"] = json!(crate::shared::state::now_iso());
            if let Some(bot) = bot {
                idea["bot"] = bot.clone();
            }
        }
        Ok(())
    })
}
