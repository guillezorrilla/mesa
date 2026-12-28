//! One conversation per dispatched check. Only the bot's checkout is shared with Home.

use serde_json::{Value, json};

use crate::automations::{holder::WAITING, to_bot};
use crate::bots::{crew, note, store};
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
        let body = note::body(&config, name)?;
        let purpose = note::text::purpose(&body);
        let prompt = format!(
            "You are {name}, running one monitor check. Leave the shared checkout unchanged. Use mesa bots items {name} to check prior findings. Use mesa bots items add {name} with --done for a new incident when permitted. Your purpose:\n{purpose}\n\n{text}"
        );
        let origin = json!({"rule": rule, "run": run["id"]});
        let check = super::launch(call, config, bot, None, Some(origin))?;
        super::typed(call, super::input(call, check, false)?, &prompt, flags)
    })
}

/// Leave the transcript available. A busy check keeps its place and the scheduler combines updates.
fn retire(call: &Call, name: &str, rule: &Value) -> Result<(), Failure> {
    let crew = crew::Crew::load(call)?;
    let checks = crew.live(name).into_iter().filter(|r| {
        r["bot"] == name && r["automation"]["rule"] == *rule && r.get("sleeping").is_none()
    });
    for check in checks {
        if !super::is_up(call, check)? {
            crate::bots::record::remove::stop(call, check)?;
            continue;
        }
        let id = check["id"].as_str().unwrap_or_default();
        let rows = crew::board(call)?;
        let row = rows.iter().find(|row| row["id"] == id);
        let waiting = || Failure::new(WAITING, format!("waiting for {name}'s monitor check {id}"));
        let row = row.ok_or_else(waiting)?;
        let state = &row["lastState"];
        let over = matches!(state["state"].as_str(), Some("failed" | "done"))
            && !to_bot::just_asked(check, row);
        if (!over && to_bot::busy(check, Some(row), to_bot::threshold(call)?).is_some())
            || crew.at_work_under(id, &rows)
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
