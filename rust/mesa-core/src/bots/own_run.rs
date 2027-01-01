//! A headless run of a bot's own agent that gets no tools and only answers: Mesa checks the answer
//! and acts on it (bots/memory/upkeep.rs, bots/look_around/look.rs).

use serde_json::{Value, json};

use crate::bots::crew;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::run::skill::{self, RunInput};
use crate::sessions::start::launch::GENERAL;

/// What the agent of `bot` answers to `input` under `skill`. Its session is the bot's, so what it
/// costs counts as the bot's, and `started` is told its id.
pub(crate) fn answer(
    call: &Call,
    config: &Value,
    bot: &Value,
    skill: &str,
    input: String,
    started: &dyn Fn(&str),
) -> Result<String, Failure> {
    let run = RunInput {
        skill,
        project: Some(GENERAL),
        session: None,
        agent: bot["agent"].as_str(),
        args: &[],
        input: Some(input),
        code: None,
        model: None,
        flags: false,
        detached: false,
        yes: false,
        automation: None,
    };
    let owned = |id: &str| {
        // Without it the answer is as good, and only the bot's usage misses the run.
        let _ = crate::sessions::record::store::edit(&crew::sessions(call), id, |record| {
            record.insert("bot".into(), bot["name"].clone());
            true
        });
        started(id);
        Some(())
    };
    let ran = skill::run_text(call, config.clone(), &run, &owned)
        .ok_or_else(|| Failure::internal("the run did not start"))??;
    let text = |key: &str| ran.get(key).and_then(Value::as_str).unwrap_or_default();
    match ran.get("ok") == Some(&json!(true)) {
        true => Ok(text("output").to_owned()),
        false => Err(Failure::internal(format!(
            "the run failed: {}",
            text("reason")
        ))),
    }
}

/// Whether the scheduler may start such a run by itself now.
pub(crate) fn may_start(call: &Call) -> bool {
    crate::automations::scheduler::installed(call).unwrap_or(false)
        && !crate::profile::managed::rules::off("bots.enabled")
        && crate::signin::may_work().is_ok()
}

/// A skill's file without its frontmatter: what the agent is told to do.
pub(crate) fn rules(skill: &str) -> &str {
    skill.splitn(3, "---\n").last().unwrap_or_default().trim()
}
