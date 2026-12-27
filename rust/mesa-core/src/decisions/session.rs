//! A session's decision assistance from its own commands (cli decisions/session.ts and
//! evaluate.ts over service.ts): `decisions off` and `on` (`setOff`), `decisions prepare` (the
//! goal's ready answer, asked as the window starts its agent), and `decisions context` and
//! `advise`, one request each through decisions/evaluate.rs as `evaluate` answers it.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data};
use crate::decisions::evaluate::{Done, How};

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    // evaluate.ts `stdinObject`: advise reads its request before the session is bound.
    let advised = if call.name == "decisions advise" {
        let example = r#"{"candidates": [...]} or {"claim": ..., "evidence": ...}"#;
        let input = crate::cli::piped::read_stdin().unwrap_or_default();
        match crate::shared::formats::js_json::parse(&String::from_utf8_lossy(&input)).flatten() {
            Some(Value::Object(mut request)) => {
                request.insert("site".into(), json!(call.arg("site")));
                Some(Value::Object(request))
            }
            Some(_) => {
                let message = format!("stdin is not a JSON object: pipe {example}");
                return Some(fail(json, "usage", &message));
            }
            None => {
                let message = format!("stdin is not JSON: pipe {example}");
                return Some(fail(json, "usage", &message));
            }
        }
    } else {
        None
    };
    let given = call.values.value("session").filter(|s| !s.is_empty());
    let session = match crate::decisions::scope::bound(call, given) {
        Ok(s) => s,
        Err(failure) => return Some(failure.answer(json)),
    };
    // A bound session's record has its id.
    let id = session["id"].as_str().unwrap_or_default().to_owned();
    let unanswered =
        || Failure::internal(format!("session {id}'s decision assistance did not read"));
    let done = |done: Option<Done>| match done {
        Some(Done::Answer(data, text)) => say_data(json, &data, &text),
        Some(Done::Refused(code, message)) => fail(json, code, &message),
        Some(Done::Printed(code)) => code,
        None => unanswered().answer(json),
    };
    Some(match call.name.as_str() {
        "decisions off" | "decisions on" => {
            let off = call.name == "decisions off";
            let dir = crate::profile::context::path_of(call, "decisions");
            let before = match crate::decisions::session_decisions::read(&dir, &id) {
                Some(Ok(state)) => state.get("off") == Some(&Value::Bool(true)),
                Some(Err(message)) => return Some(fail(json, "invalid_config", &message)),
                None => return Some(unanswered().answer(json)),
            };
            let changed = crate::decisions::evaluate::change(&dir, &id, |m| {
                m.shift_remove("off");
                if off {
                    m.insert("off".into(), json!(true));
                }
            });
            if changed.is_none() {
                return Some(unanswered().answer(json));
            }
            let data = json!({"session": id, "off": off, "changed": before != off});
            let word = if off { "off" } else { "on" };
            say_data(
                json,
                &data,
                &format!("decision assistance {word} for session {id}"),
            )
        }
        "decisions prepare" => {
            let (model, opted) = crate::decisions::status::model_of(call)?;
            let dir = crate::profile::context::path_of(call, "decisions");
            let turned_off = matches!(crate::decisions::session_decisions::read(&dir, &id),
                Some(Ok(state)) if state.get("off") == Some(&Value::Bool(true)));
            let why = if model == "none" {
                Some(crate::decisions::evaluate::NO_MODEL.to_owned())
            } else if turned_off {
                Some(format!("decision assistance is off for session {id}"))
            } else if crate::decisions::status::site_mode(&model, "relevance", opted).0
                != "automatic"
            {
                Some(format!(
                    "{model} is not proven for automatic relevance advice"
                ))
            } else {
                None
            };
            let goal = session
                .get("goal")
                .and_then(Value::as_str)
                .map(crate::shared::formats::schema::js_trim);
            let why = why.or_else(|| {
                goal.is_none_or(str::is_empty)
                    .then(|| "no saved goal".into())
            });
            if let Some(reason) = why {
                let data = json!({"session": id, "prepared": false, "reason": reason});
                let text = format!("no ready answer for session {id}: {reason}");
                return Some(say_data(json, &data, &text));
            }
            // DEADLINE_MS.automatic.
            let how = How {
                automatic: true,
                seconds: 3,
            };
            let request = json!({"site": "relevance"});
            let evaluation = match crate::decisions::evaluate::evaluate_with(
                call, &session, &request, false, None, &how,
            ) {
                Some(Done::Answer(data, _)) => data["evaluation"].clone(),
                other => return Some(done(other)),
            };
            let prepared = evaluation["status"] != "unavailable";
            let status = evaluation["status"].as_str().unwrap_or_default();
            let text = if prepared {
                format!("ready answer for session {id}: {status}")
            } else {
                let reason = evaluation["reason"].as_str().unwrap_or("unavailable");
                format!("no ready answer for session {id}: {reason}")
            };
            let data = json!({"session": id, "prepared": prepared, "evaluation": evaluation});
            say_data(json, &data, &text)
        }
        "decisions context" if call.values.given("local") => {
            let goal = session
                .get("goal")
                .and_then(Value::as_str)
                .map(crate::sessions::start::open::without_brief)
                .unwrap_or_default();
            let query = call.one("query").unwrap_or(goal).trim();
            if query.is_empty()
                || (call.one("query").is_some() && query.encode_utf16().count() > 300)
            {
                return Some(fail(json, "usage", "Enter a query of 1 to 300 characters"));
            }
            let config = match crate::profile::config::loaded(call) {
                Ok(config) => config,
                Err(code) => return Some(code),
            };
            let vault = config["vault"].as_str()?;
            let found = match crate::decisions::context::sources_of(
                call, vault, &session, query, true, None,
            )? {
                Ok(found) => found,
                Err(failure) => return Some(failure.answer(json)),
            };
            let (_, _, sent) = crate::decisions::context::packet(query, &found.sources);
            let (mut data, lines) =
                crate::decisions::context::context(&session, query, found.hub, &sent, &Value::Null);
            let advice = if sent.is_empty() {
                "No matching passage. Try two specific words from a decision."
            } else {
                "Local matches before model ranking. No feedback saved."
            };
            data.insert("advice".into(), json!(advice));
            say_data(
                json,
                &Value::Object(data),
                &format!("{advice}\n{}", lines.join("\n")),
            )
        }
        "decisions context" => {
            let mut request = json!({"site": "relevance"});
            if let Some(query) = call.one("query").filter(|q| !q.is_empty()) {
                request["query"] = json!(query);
            }
            done(crate::decisions::evaluate::evaluate(
                call,
                &session,
                &request,
                given.is_none(),
                None,
            ))
        }
        // decisions advise: the site checked first (cli/checks.rs), its request read above.
        _ => {
            let request = advised.unwrap_or_default();
            done(crate::decisions::evaluate::evaluate(
                call,
                &session,
                &request,
                given.is_none(),
                None,
            ))
        }
    })
}
