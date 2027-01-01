//! One conversation per dispatched check. Only the bot's checkout is shared with Home.

use serde_json::{Value, json};

use crate::automations::{holder::WAITING, to_bot};
use crate::bots::{checks, crew, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::sessions::{end::stop::put_to_sleep, input::send};

pub(crate) fn ask(
    call: &Call,
    name: &str,
    run: &Value,
    text: &str,
    flags: send::Flags,
) -> Result<super::Asked, Failure> {
    crate::profile::managed::rules::on("bots.enabled")?;
    let config = crate::profile::config::opened(call)?;
    super::alone(call, name, |bot| {
        if store::is_paused(bot) {
            return Err(Failure::new(WAITING, super::held::refusal(name)));
        }
        let rule = &run["rule"]["name"];
        retire(call, name, rule)?;
        let brief = super::brief::check(&config, bot)?;
        let prompt = format!("{brief}\n\n{text}\n\n{}", checks::TOLD);
        let mut origin = json!({"rule": rule, "run": run["id"]});
        if checks::troubled(&crew::Crew::load(call)?, name, rule) {
            origin["troubled"] = json!(true);
        }
        let check = super::launch(call, config, bot, None, Some(origin))?;
        let id = super::id_of(&check.record);
        let mut asked = super::typed(call, super::input(call, check, false)?, &prompt, flags)
            .map_err(|mut failure| {
                if send::typed_nothing(&failure)
                    && let Err(err) = crate::sessions::ops::archived(call, &id)
                {
                    failure
                        .message
                        .push_str(&format!(". Could not retire check {id}: {}", err.message));
                }
                failure
            })?;
        // Keep a short handoff goal after delivery so the host never sends it as a second prompt.
        let goal = format!(
            "Continue {name}'s monitor check for {} using the handoff note. Leave the shared checkout unchanged.",
            rule.as_str().unwrap_or_default()
        );
        if crate::sessions::record::store::edit(&crew::sessions(call), &asked.session, |r| {
            r.insert("goal".into(), json!(goal));
            true
        })
        .is_none()
        {
            asked.sent.warning = crate::sessions::start::launch::join_warnings(
                asked.sent.warning,
                Some("Check sent, but its handoff goal could not be saved".into()),
            );
        }
        Ok(asked)
    })
}

/// Leave the transcript available. A busy check keeps its place and the scheduler combines updates.
fn retire(call: &Call, name: &str, rule: &Value) -> Result<(), Failure> {
    let crew = crew::Crew::load(call)?;
    let checks = crew.live(name).into_iter().filter(|r| {
        r["bot"] == name && r["automation"]["rule"] == *rule && r.get("sleeping").is_none()
    });
    for check in checks {
        let id = check["id"].as_str().unwrap_or_default();
        let rows = crew::board(call)?;
        let waiting = || Failure::new(WAITING, format!("waiting for {name}'s monitor check {id}"));
        if crew.at_work_under(id, &rows) {
            return Err(waiting());
        }
        if !super::is_up(call, check)? {
            crate::bots::record::remove::stop(call, check)?;
            continue;
        }
        let row = rows.iter().find(|row| row["id"] == id);
        let row = row.ok_or_else(waiting)?;
        let state = &row["lastState"];
        let over = matches!(state["state"].as_str(), Some("failed" | "done"))
            && !to_bot::just_asked(check, row);
        if (!over && to_bot::busy(check, Some(row), to_bot::threshold(call)?).is_some())
            || !put_to_sleep(call, &crew::sessions(call), id, |now| {
                to_bot::unused(now, &state["at"])
            })
            .map_err(Failure::internal)?
        {
            return Err(waiting());
        }
    }
    Ok(())
}
