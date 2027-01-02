//! `mesa bots pass`, which a bot runs, and `mesa bots passes`, which also gives each answer that waits.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use super::turns;
use crate::bots::crew::{Crew, guard};
use crate::bots::home::{chats, held};
use crate::bots::{store, usage};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::formats::schema::js_trim;
use crate::shared::text::untrusted::{short, typeable};

const TEXT_CHARS: usize = 8_000;

/// `mesa bots pass`: the request typed into a new separate chat of the other bot.
pub(crate) fn pass(call: &Call) -> Result<ExitCode, Failure> {
    crate::profile::managed::rules::on("bots.enabled")?;
    let text = typeable(js_trim(call.arg("text")));
    if text.is_empty() || text.chars().count() > TEXT_CHARS {
        let message = format!("a request is 1 to {TEXT_CHARS} characters long");
        return Err(Failure::usage(message));
    }
    let bots = store::list(call)?;
    let to = store::get(call, call.arg("name"))?;
    let crew = Crew::load(call)?;
    let from = guard::may_pass(&crew, &bots, &to)?;
    let name = to["name"].as_str().unwrap_or_default();
    if store::is_paused(&to) {
        return Err(Failure::usage(held::refusal(name)));
    }
    if usage::over_budget(call, &to)? {
        let message = format!("{name} has spent its weekly budget, so it takes no request");
        return Err(Failure::usage(message));
    }
    let window = crate::profile::context::window_id().unwrap_or_default();
    // A worker of the bot asks for the chat it works for, which hears the answer.
    let asker = crew.chat_of(&window).cloned().unwrap_or_default();
    let added = super::change(call, |passes| {
        let within = passes.iter().find(|pass| pass["id"] == asker["botPass"]);
        let chain = super::chain(passes, &from, &to, within)?;
        let last = passes
            .iter()
            .filter_map(|p| p["id"].as_str()?[1..].parse::<u64>().ok());
        let pass = json!({"id": format!("r{}", last.max().unwrap_or_default() + 1),
            "from": from["id"], "fromSession": asker["id"], "to": to["id"], "text": text,
            "chain": chain, "state": "asked", "at": crate::shared::state::now_iso()});
        passes.push(pass.clone());
        Ok(pass)
    })?;
    let pass = added.map_err(|why: String| Failure::usage(why))?;
    let id = pass["id"].as_str().unwrap_or_default();
    let who = from["name"].as_str().unwrap_or_default();
    let title = short(&format!("From {who}: {text}"), 60).unwrap_or_default();
    let also = Map::from_iter([("botPass".to_owned(), json!(id))]);
    let asked = chats::go_on(call, name, None, (title, also), |_| {
        turns::request(who, &pass)
    });
    let session = match asked {
        Ok(session) => session,
        Err(failure) => {
            super::change(call, |passes| passes.retain(|pass| pass["id"] != id))?;
            return Err(failure);
        }
    };
    super::edit(call, id, |pass| pass["session"] = json!(session))?;
    let said = format!(
        "{id}: {name} works on it in {session}. Its answer comes as your next prompt, so end your turn"
    );
    let data = json!({"id": id, "to": name, "session": session});
    Ok(say_data(call.json, &data, &said))
}

/// `mesa bots passes`: what bots asked each other, the newest first; a bot sees its own.
pub(crate) fn list(call: &Call) -> Result<ExitCode, Failure> {
    // What gives an answer is Mesa, never the bot that looks: it would go in that one's name.
    if crate::profile::context::window_id().is_none() {
        turns::settle(call)?;
    }
    let bots = store::list(call)?;
    let crew = Crew::load(call)?;
    let own = crew.caller_bot();
    let name = |id: &Value| store::by_id(&bots, id).and_then(|bot| bot["name"].as_str());
    let rows: Vec<Value> = super::all(call)?
        .into_iter()
        .rev()
        .filter_map(|mut pass| {
            let (from, to) = (name(&pass["from"])?, name(&pass["to"])?);
            if own.is_some_and(|own| own != from) {
                return None;
            }
            (pass["from"], pass["to"]) = (json!(from), json!(to));
            let pass_ = pass.as_object_mut()?;
            for internal in ["chain", "tries", "idleAt", "toldAt"] {
                pass_.shift_remove(internal);
            }
            Some(pass)
        })
        .collect();
    let line = |pass: &Value| {
        let text = |key: &str| pass[key].as_str().unwrap_or_default();
        let said = short(text("text"), 80).unwrap_or_default();
        format!(
            "{}  {}  {} to {}  {said}",
            text("id"),
            text("state"),
            text("from"),
            text("to")
        )
    };
    let text = match rows.is_empty() {
        true => "no bot passed a request on".to_owned(),
        false => rows.iter().map(line).collect::<Vec<_>>().join("\n"),
    };
    Ok(say_data(call.json, &json!({"passes": rows}), &text))
}
