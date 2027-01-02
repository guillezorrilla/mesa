//! `mesa bots remove`: the bot's record taken out once no session of it runs, then its worktree
//! when that has no change; its vault note and its branch stay.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::bots::{advisor, note, store};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub(crate) fn remove(call: &Call, bot: &Value) -> Result<ExitCode, Failure> {
    crew::refuse_from_a_bot(&Crew::load(call)?, "removing a bot")?;
    let (data, text) = removed(call, bot, call.values.given("stop"))?;
    Ok(say_data(call.json, &data, &text))
}

/// Refused when `bot` has sessions that have not ended and `stop_first` is not said, or advises others.
pub(crate) fn refused(
    crew: &Crew,
    bots: &[Value],
    bot: &Value,
    stop_first: bool,
) -> Result<(), Failure> {
    let name = bot["name"].as_str().unwrap_or_default();
    let live = crew.live(name);
    let ids: Vec<&str> = live.iter().filter_map(|r| r["id"].as_str()).collect();
    if !ids.is_empty() && !stop_first {
        let message = format!(
            "{name} has sessions that have not ended ({}); stop them, or run mesa bots remove {name} --stop",
            ids.join(", ")
        );
        return Err(Failure::usage(message).with(json!({"sessions": ids})));
    }
    if let advised @ [first, ..] = &advisor::link::advised_by(bots, name)[..] {
        let message = format!(
            "{name} is the advisor of {}: give each another advisor, or none (mesa bots set {first} advisor \"\"), then remove it",
            advised.join(", ")
        );
        return Err(Failure::usage(message));
    }
    Ok(())
}

/// `bot` taken out, its sessions stopped first with `stop`: what that did, and the same in words.
pub(crate) fn removed(
    call: &Call,
    bot: &Value,
    stop_first: bool,
) -> Result<(Value, String), Failure> {
    let crew = Crew::load(call)?;
    let name = bot["name"].as_str().unwrap_or_default();
    refused(&crew, &store::list(call)?, bot, stop_first)?;
    let live: Vec<Value> = crew.live(name).into_iter().cloned().collect();
    let ids: Vec<&str> = live.iter().filter_map(|r| r["id"].as_str()).collect();
    for record in &live {
        stop(call, record)?;
    }
    let rules = crate::automations::rules::disable_of_bot(call, name)?;
    store::update(call, |bots| {
        let at = store::position(bots, name).ok_or_else(|| store::unknown(name))?;
        bots.remove(at);
        Ok(())
    })?;
    let forgot = [
        crate::bots::memory::log::KEPT.forget(call, bot),
        crate::bots::look_around::store::KEPT.forget(call, bot),
    ];
    let failed = forgot.into_iter().filter_map(Result::err);
    let mut warnings: Vec<String> = failed.map(|e| e.message).collect();
    advisor::overdue::pass_on(call);
    let path = note::path(name);
    let mut data = json!({"bot": bot, "note": path, "stopped": ids, "rulesDisabled": rules});
    let mut text = format!("removed {name}; its note {path} stays in the vault");
    if rules > 0 {
        text.push_str(&format!(", and its {rules} rules are turned off"));
    }
    match crate::bots::home::worktree::remove(call, bot) {
        Ok(None) => {}
        Ok(Some(worktree)) => {
            let branch = crate::bots::home::worktree::branch(bot);
            text.push_str(&format!(", and its branch {branch} in the project"));
            data["worktree"] = json!({"removed": worktree, "branch": branch});
        }
        Err(why) => warnings.push(why),
    }
    if !warnings.is_empty() {
        let why = warnings.join("\n");
        text.push_str(&format!("\nwarning: {why}"));
        data["warning"] = json!(why);
    }
    Ok((data, text))
}

/// The session `record` stopped as `mesa stop` does.
pub(crate) fn stop(call: &Call, record: &Value) -> Result<(), Failure> {
    let id = record["id"].as_str().unwrap_or_default();
    let refused = |why: String| Failure::internal(format!("could not stop session {id}: {why}"));
    crate::sessions::end::stop::stoppable(call, record)
        .map_err(|failed| refused(failed.message))?;
    crate::sessions::end::stop::stop_session(call, &crew::sessions(call), record, false)
        .map(|_| ())
        .map_err(|failed| refused(failed.message))
}
