//! How a monitor check went, kept on its session's record under `checked`: what the check recorded
//! itself (`mesa bots checked`), or that its turn failed.

pub(crate) mod notice;

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::{self, Crew};
use crate::bots::goals::proactive::Runs;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::formats::js_json::truthy;

const CHARS: usize = 300;

/// What every check is told to do last.
pub(crate) const TOLD: &str = "Last, before your final summary, record how this check went, once: mesa bots checked \"<one line: what you read and what it says>\". Add --found only when this check added or changed a finding. Add --blocked \"<source: the setup step>\" only when a source this check lists could not be read; one it does not list never counts. The person is told only of what you record with these two.";

/// How `run` of the bot `name`'s `rule` went, with what a monitor check recorded.
pub(crate) fn went(crew: &Crew, name: &str, rule: &Value, run: &Value) -> Value {
    let mut went = Runs::went(run);
    if rule.get("monitor").is_some() && run["status"] == "done" {
        went["checked"] = of_run(crew, name, &run["id"]).clone();
    }
    went
}

/// `mesa bots checked`: the result of the check this runs in.
pub(crate) fn checked(call: &Call) -> Result<ExitCode, Failure> {
    let crew = Crew::load(call)?;
    let id = crate::profile::context::window_id()
        .filter(|id| {
            crew.record(id)
                .is_some_and(|r| crew::is_check(r) && !crew::is_over(r))
        })
        .ok_or_else(|| Failure::usage("mesa bots checked runs inside a bot's own monitor check"))?;
    let redactor = crate::vault::save::Redactor::of(&crate::profile::config::opened(call)?);
    let line = |what: &str, text: &str| {
        let text = redactor.whole(&crate::shared::text::one_line::one_line(text));
        match text.chars().count() {
            0 => Err(Failure::usage(format!("{what} is empty"))),
            n if n > CHARS => Err(Failure::usage(format!(
                "{what} has at most {CHARS} characters, not {n}: say it shorter"
            ))),
            _ => Ok(text),
        }
    };
    let text = line("the result", call.arg("text"))?;
    let mut checked = json!({"at": crate::shared::state::now_iso(), "text": text});
    if call.values.given("found") {
        checked["found"] = json!(true);
    }
    if let Some(blocked) = call.values.value("blocked") {
        checked["blocked"] = json!(line("what blocked it", blocked)?);
    }
    crate::sessions::record::store::edit(&crew::sessions(call), &id, |r| {
        r.insert("checked".into(), checked.clone());
        true
    })
    .ok_or_else(|| Failure::internal(format!("session {id} could not keep the result")))?;
    let said = format!("recorded: {text}");
    Ok(say_data(
        call.json,
        &json!({"session": id, "checked": checked}),
        &said,
    ))
}

/// What `checked` becomes when a turn of the check `record` failed, with what its agent said of it.
/// None once it has a result, or when the turn was one the person asked for afterwards.
pub(crate) fn failed(call: &Call, record: &Value, said: Option<&str>) -> Option<Value> {
    let events = record["events"].as_array().into_iter().flatten();
    if !crew::is_check(record)
        || record["checked"].is_object()
        || events.filter(|e| e["type"] == "send").count() > 1
    {
        return None;
    }
    let config = crate::profile::config::opened(call).unwrap_or_default();
    let said = crate::shared::text::one_line::one_line(said.unwrap_or_default());
    let said = crate::vault::save::Redactor::of(&config).whole(&said);
    let text = match said.as_str() {
        "" => "Its turn failed before it finished.".to_owned(),
        said => said.chars().take(CHARS).collect(),
    };
    Some(json!({"at": crate::shared::state::now_iso(), "text": text, "failed": true}))
}

/// The newest of `bot`'s checks that `of` picks by their `automation`.
fn newest<'a>(crew: &'a Crew, bot: &str, of: impl Fn(&Value) -> bool) -> Option<&'a Value> {
    crew.records()
        .filter(|r| r["bot"] == bot && crew::is_check(r) && of(&r["automation"]))
        .max_by_key(|r| (r["automation"]["run"].as_str(), r["startedAt"].as_str()))
}

/// What the check of `bot` that the run `run` started recorded; null for nothing.
pub(crate) fn of_run<'a>(crew: &'a Crew, bot: &str, run: &Value) -> &'a Value {
    newest(crew, bot, |a| a["run"] == *run).map_or(&Value::Null, |r| &r["checked"])
}

/// Whether the last check of `bot`'s `rule` did not do its work, so the person was told already.
pub(crate) fn troubled(crew: &Crew, bot: &str, rule: &Value) -> bool {
    newest(crew, bot, |a| a["rule"] == *rule).is_some_and(|r| in_trouble(&r["checked"]))
}

/// Whether the turn `record` finished at `at` was a check's own, whose result says what the person
/// is to hear; not one the person asked for afterwards.
pub(crate) fn told(record: &Value, at: &str) -> bool {
    let Some(checked) = record["checked"]["at"].as_str() else {
        return false;
    };
    let asked = |e: &Value| {
        let sent = e["at"].as_str();
        e["type"] == "send" && sent.is_some_and(|sent| checked < sent && sent <= at)
    };
    checked <= at && !record["events"].as_array().into_iter().flatten().any(asked)
}

/// Whether a check with the result `checked` did not do its work.
fn in_trouble(checked: &Value) -> bool {
    checked.get("blocked").is_some() || truthy(&checked["failed"])
}
