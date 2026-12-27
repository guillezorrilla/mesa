//! `mesa bots suggest`, `mesa bots suggest accept` and `mesa bots suggest dismiss`.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::record::avatar;
use crate::bots::record::create::New;
use crate::bots::suggest::{gather, idea, store};
use crate::bots::templates::command::{finish, shown};
use crate::bots::templates::{catalog, needs::Needs};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::run::skill::{self, RunInput};
use crate::sessions::start::launch::GENERAL;

const SKILL: &str = "bot-suggestions";
const DAYS: u32 = 30;
const MOST_DAYS: u32 = 365;

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "bots suggest accept" => accept(call),
        "bots suggest dismiss" => {
            let id = call.arg("id");
            store::get(call, id)?;
            store::answer(call, id, None)?;
            let text = format!("dismissed {id}; it stays away for 90 days");
            Ok(say_data(
                call.json,
                &json!({"id": id, "state": "dismissed"}),
                &text,
            ))
        }
        _ => suggest(call),
    }
}

fn days(call: &Call) -> Result<u32, Failure> {
    let Some(given) = call.values.value("days") else {
        return Ok(DAYS);
    };
    let days = given
        .parse()
        .ok()
        .filter(|days| (1..=MOST_DAYS).contains(days));
    days.ok_or_else(|| {
        let message = format!("--days is a whole number from 1 to {MOST_DAYS}, not {given}");
        Failure::usage(message)
    })
}

fn suggest(call: &Call) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    let days = days(call)?;
    let project = call.values.value("project").filter(|p| !p.is_empty());
    if let Some(project) = project {
        crate::projects::registry::registered_failure(call, project)?;
    }
    let templates = catalog::all(call)?.0;
    let sessions = gather::sessions(call, &config, project, days)?;
    let count = sessions.len();
    let input = gather::input(&sessions, &templates);
    let mut data = json!({"sessions": count, "days": days, "enough": count >= gather::ENOUGH,
        "estimatedCostUsd": gather::cost(call, &config, &input)});
    if count < gather::ENOUGH {
        let names: Vec<&str> = templates
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        let message = format!(
            "Not enough history yet: {count} of the {} sessions it takes, in the last {days} days",
            gather::ENOUGH
        );
        data["message"] = json!(message);
        data["suggestions"] = json!(waiting(call, &config, &templates, project)?);
        let text = format!(
            "{message}. Start from a template instead: {}",
            names.join(", ")
        );
        return Ok(say_data(call.json, &data, &text));
    }
    if call.values.given("dry-run") {
        data["suggestions"] = json!(waiting(call, &config, &templates, project)?);
        let cost = match data["estimatedCostUsd"].as_f64() {
            Some(usd) => format!(
                "about {}",
                crate::shared::formats::js_json::usd(usd, Some(2))
            ),
            None => "an unknown amount".to_owned(),
        };
        let text = format!(
            "would read the goals of {count} sessions of the last {days} days, for {cost}; nothing was sent{}",
            listed(&data["suggestions"])
        );
        return Ok(say_data(call.json, &data, &text));
    }
    let run = RunInput {
        skill: SKILL,
        project: Some(GENERAL),
        session: None,
        agent: None,
        args: &[],
        input: Some(input),
        code: None,
        model: None,
        flags: false,
        detached: false,
        yes: false,
        automation: None,
    };
    let ran = skill::run_text(call, config.clone(), &run, &|_| Some(()))
        .ok_or_else(|| Failure::internal("the run did not start"))??;
    data["run"] = json!(skill::run_info(&ran));
    let text = |key: &str| ran.get(key).and_then(Value::as_str).unwrap_or_default();
    let found = match ran.get("ok") == Some(&json!(true)) {
        true => idea::read(text("output"), &sessions, &templates),
        false => Err(Failure::internal(format!(
            "the run failed: {}",
            text("reason")
        ))),
    };
    let (ideas, dropped) = found.map_err(|failure| failure.with(json!({"run": data["run"]})))?;
    store::replace(call, project, ideas)?;
    let open = waiting(call, &config, &templates, project)?;
    let kept = crate::receipts::write::record(
        call,
        crate::receipts::write::Action {
            kind_type: "action",
            kind: "bot-suggestions",
            summary: format!("Suggested {} from {count} sessions", bots(open.len())),
            project: project.map(str::to_owned),
            session: ran
                .get("session")
                .and_then(Value::as_str)
                .map(str::to_owned),
            inputs: json!({"sessions": count, "days": days}),
            outputs: json!({"suggestions": open.len(), "dropped": dropped}),
            cost: ran.get("costUsd").cloned(),
            ..Default::default()
        },
    );
    let text = match open.is_empty() {
        true => format!("read {count} sessions and found no work that repeats"),
        false => format!("read {count} sessions{}", listed(&json!(open))),
    };
    data["suggestions"] = json!(open);
    data["dropped"] = json!(dropped);
    let kept = kept.unwrap_or((Value::Null, Some("no receipt was written".to_owned())));
    Ok(crate::receipts::write::recorded(
        call.json, data, &text, kept,
    ))
}

fn bots(count: usize) -> String {
    format!("{count} bot{}", if count == 1 { "" } else { "s" })
}

/// The suggestions that wait, as lines after a sentence.
fn listed(open: &Value) -> String {
    let each = open.as_array().into_iter().flatten().map(|idea| {
        let template = &idea["template"];
        let text = |key: &str| template[key].as_str().unwrap_or_default();
        format!(
            "\n{}  {}: {} ({} sessions since {}; mesa bots suggest accept {})",
            idea["id"].as_str().unwrap_or_default(),
            text("name"),
            text("pitch"),
            idea["sessions"].as_array().map_or(0, Vec::len),
            idea["since"]
                .as_str()
                .unwrap_or_default()
                .get(..10)
                .unwrap_or_default(),
            idea["id"].as_str().unwrap_or_default(),
        )
    });
    each.collect()
}

/// The suggestions that wait for an answer, each as the template it is, with the sessions it stands on;
/// not one a bot there is does already.
fn waiting(
    call: &Call,
    config: &Value,
    templates: &[Value],
    project: Option<&str>,
) -> Result<Vec<Value>, Failure> {
    let open = store::open(call)?;
    if open.is_empty() {
        return Ok(Vec::new());
    }
    let mut does = Vec::new();
    let bots = crate::bots::store::list(call)?;
    let mut avatars = avatar::taken(&bots);
    for bot in bots {
        let bot = crate::bots::command::shown(config, bot)?;
        does.push(bot["purpose"].as_str().unwrap_or_default().to_owned());
    }
    let sessions = crate::profile::context::path_of(call, "sessions");
    let mut waiting = Vec::new();
    for own in open {
        let on = own["project"].as_str();
        let of = templates.iter().find(|t| t["id"] == own["template"]);
        let purposes = [Some(&own), of].into_iter().flatten();
        let done = purposes.filter_map(|p| p["purpose"].as_str());
        if project.is_some_and(|project| on != Some(project))
            || done
                .into_iter()
                .any(|purpose| does.iter().any(|bot| idea::alike(bot, purpose)))
        {
            continue;
        }
        let Ok(mut template) = idea::as_template(&own, templates) else {
            continue;
        };
        if template.get("avatar").is_none() {
            let taken: Vec<&str> = avatars.iter().map(String::as_str).collect();
            let picked = avatar::pick(template["id"].as_str().unwrap_or_default(), &taken);
            avatars.push(picked.clone());
            template["avatar"] = json!(picked);
        }
        let titled = |id: &Value| {
            let record = id.as_str().and_then(|id| {
                crate::sessions::record::store::get(std::path::Path::new(&sessions), id)
            });
            let text = |key: &str| record.as_ref()?.get(key)?.as_str().map(str::to_owned);
            let title = text("name").or_else(|| text("goal"));
            let title = title.and_then(|t| crate::shared::text::untrusted::short(&t, 80));
            json!({"id": id, "title": title.unwrap_or_else(|| "a removed session".to_owned())})
        };
        let ids = own["sessions"].as_array().into_iter().flatten();
        let needs = Needs::on(call, on).of(&template);
        waiting.push(json!({"id": own["id"], "at": own["at"], "since": own["since"], "project": own.get("project"),
            "sessions": ids.map(titled).collect::<Vec<Value>>(), "template": shown(&template, &needs, on)}));
    }
    Ok(waiting)
}

fn accept(call: &Call) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    let id = call.arg("id");
    let own = store::get(call, id)?;
    let template = idea::as_template(&own, &catalog::all(call)?.0)?;
    let mut given = New::given(call, call.values.value("name"));
    if let (None, Some(project)) = (call.values.value("project"), own["project"].as_str()) {
        given.fields.push(("project", project));
    }
    finish(call, &config, &template, given, |bot| {
        store::answer(call, id, Some(&bot["id"]))
    })
}
