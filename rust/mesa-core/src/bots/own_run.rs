//! A headless run of a bot's own agent that gets no tools and only answers: Mesa checks the answer
//! and acts on it (bots/memory/upkeep.rs, bots/look_around/look.rs).

use serde_json::{Value, json};

use crate::automations::cron;
use crate::bots::entries::Entries;
use crate::bots::{crew, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::run::skill::{self, RunInput};
use crate::sessions::start::launch::GENERAL;
use crate::shared::formats::schema::iso_ms;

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

/// The scheduler's turn at the runs `kept` has: the first bot whose run is due by the `cron` of its
/// entry has it, and the next ones at the next ticks, so that no rule waits for more than one. `run`
/// gives how it went; a failure is said as `what`'s.
pub(crate) fn scheduled(
    call: &Call,
    what: &str,
    kept: &Entries,
    cron: impl Fn(&Value) -> Option<String>,
    run: impl Fn(&Value, &Value) -> Result<Value, Failure>,
) {
    if !kept.path(call).is_file() || !may_start(call) {
        return;
    }
    if let Err(failure) = turn(call, kept, cron, run) {
        eprintln!("{what}: {}", failure.message);
    }
}

fn turn(
    call: &Call,
    kept: &Entries,
    cron: impl Fn(&Value) -> Option<String>,
    run: impl Fn(&Value, &Value) -> Result<Value, Failure>,
) -> Result<(), Failure> {
    let config = crate::profile::config::opened(call)?;
    let (bots, now) = (store::list(call)?, crate::shared::state::scheduler_now());
    for entry in kept.all(call)? {
        let Some(bot) = store::by_id(&bots, &entry["bot"]) else {
            continue;
        };
        let since = entry["since"].as_str().and_then(iso_ms).unwrap_or(now);
        let due = cron(&entry).and_then(|cron| cron::due(&cron, since, now));
        if due.flatten().is_none() {
            continue;
        }
        match run(&config, bot) {
            Ok(last) if last["outcome"] == "skipped" => {}
            Ok(_) => break,
            Err(failure) => {
                // One that fails waits for its next time, and holds up no other bot.
                kept.update(call, bot, |entry| {
                    entry["since"] = json!(crate::shared::state::now_iso());
                })?;
                return Err(failure);
            }
        }
    }
    Ok(())
}

/// Whether the scheduler may start such a run by itself now.
fn may_start(call: &Call) -> bool {
    crate::automations::scheduler::installed(call).unwrap_or(false)
        && !crate::profile::managed::rules::off("bots.enabled")
        && crate::signin::may_work().is_ok()
}

/// A skill's file without its frontmatter: what the agent is told to do.
pub(crate) fn rules(skill: &str) -> &str {
    skill.splitn(3, "---\n").last().unwrap_or_default().trim()
}
