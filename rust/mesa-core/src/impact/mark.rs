//! `impact mark` (impact/service.ts `impactService().mark`): `momentOf` finds the Moment, a
//! Decision log line that changed something or a receipt that wrote notes, and one `marked` line
//! is appended to the log. A log or receipt that does not read is an error.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::{failures, lessons};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, fail, say_data};
use crate::decisions::log::{self, Filter};
use crate::impact::report::written_notes;
use crate::profile::context;

use crate::vault::{reading::decision, save};

/// `impact mark`: `momentOf`, then one `marked` line appended to the Decision log.
pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(mark(call).unwrap_or_else(|code| code))
}

struct Source {
    session: Option<Value>,
    project: Option<Value>,
    notes: Vec<String>,
}

fn source(
    call: &Call,
    entries: &[log::Entry],
    prior: Option<&log::Entry>,
    history: &[log::Entry],
) -> Result<Source, ExitCode> {
    let json = call.json;
    let broken = |what: String| Failure::internal(format!("{what} does not read")).answer(json);
    let moment = call.arg("moment");
    let held = crate::shared::formats::js_json::hold(moment);
    let line = entries.iter().find(|e| {
        e.is_decision()
            && e.text("id") == Some(&held)
            && e.fields.get("changed") == Some(&Value::Bool(true))
    });

    let mut notes = Vec::new();
    if let Some(path) = line.and_then(|e| e.text("note")) {
        notes.push(path.to_owned());
    }
    let (session, project) = match line {
        Some(e) => (
            e.fields.get("session").cloned(),
            e.fields.get("project").cloned(),
        ),
        None if call.values.given("undo")
            && let Some(prior) = prior =>
        {
            let fields = &prior.fields;
            (
                fields.get("session").cloned(),
                fields.get("project").cloned(),
            )
        }
        None if moment.starts_with("failure-") => {
            let config = crate::profile::config::loaded(call)?;
            let groups = failures::groups(
                call,
                config["vault"].as_str().unwrap_or_default(),
                &Filter {
                    since: None,
                    session: None,
                    project: None,
                },
                history,
                Some(moment),
            );
            let group = groups
                .iter()
                .find(|g| g["id"] == moment)
                .ok_or_else(|| fail(json, "not_found", "Repeated failure no longer available"))?;
            if group["fixUnavailable"] == true {
                return Err(fail(
                    json,
                    "internal",
                    "Could not check for a current fix. Refresh Impact and try again",
                ));
            }
            if group["fix"].is_string() || !call.values.given("lesson") {
                return Err(crate::cli::output::usage_error(
                    json,
                    "Use the current fix or supply a lesson for an unresolved failure",
                ));
            }
            (Some(Value::Null), Some(group["project"].clone()))
        }
        None => {
            let config = crate::profile::config::loaded(call)?;
            let vault = Path::new(config["vault"].as_str().unwrap_or_default());
            let named = format!("-{moment}.md");
            let receipts = vault.join("receipts").display().to_string();
            let file = crate::receipts::store::files(vault)
                .ok_or_else(|| broken(receipts))?
                .into_iter()
                .find(|p| p.ends_with(&named));
            let receipt = match file {
                Some(path) => Some(
                    crate::receipts::store::read(vault, &path)
                        .ok_or_else(|| broken(format!("receipt {path}")))?,
                ),
                None => None,
            };
            let missing = || {
                fail(
                    json,
                    "not_found",
                    &format!("no Moment with id {moment}; see mesa impact --json"),
                )
            };
            let r = receipt
                .filter(|r| {
                    r.id == moment
                        && r.fields
                            .get("profile")
                            .is_some_and(|p| p == context::current(call).as_str())
                })
                .ok_or_else(missing)?;
            notes = written_notes(&r).ok_or_else(|| broken(format!("receipt {}", r.path)))?;
            if notes.is_empty() {
                return Err(missing());
            }
            let field = |k: &str| Some(r.fields.get(k).cloned().unwrap_or(Value::Null));
            (field("session"), field("project"))
        }
    };
    Ok(Source {
        session,
        project,
        notes,
    })
}

fn mark(call: &Call) -> Result<ExitCode, ExitCode> {
    let json = call.json;
    let broken = |what: String| Failure::internal(format!("{what} does not read")).answer(json);
    let moment = call.arg("moment");
    let dir = context::path_of(call, "decisionLog");
    let none = Filter {
        since: None,
        session: None,
        project: None,
    };
    let undo = call.values.given("undo");
    let version = log::impact_version(Path::new(&dir))
        .ok_or_else(|| broken(format!("Impact journal in {dir}")))?;
    let history = log::marks(Path::new(&dir), None)
        .ok_or_else(|| broken(format!("the Decision log in {dir}")))?;
    let saved = history.iter().find(|e| e.text("moment") == Some(moment));
    // A broken monthly model log must not block revocation of an approved lesson.
    let entries = if undo && saved.is_some() {
        Vec::new()
    } else {
        log::read(Path::new(&dir), &none)
            .ok_or_else(|| broken(format!("the Decision log in {dir}")))?
    };
    let prior = saved.or_else(|| entries.iter().find(|e| e.text("moment") == Some(moment)));

    let failure = moment.starts_with("failure-");
    let Source {
        session,
        project,
        notes,
    } = source(call, &entries, prior, &history)?;
    let invalid = |why: &str| crate::cli::output::usage_error(json, why);
    let lesson = call.values.given("lesson");
    if lesson
        && ["lesson", "when", "tool", "path", "reason", "supersedes"]
            .iter()
            .any(|k| call.values.values(k).len() > 1)
    {
        return Err(invalid("Supply each lesson field only once"));
    }
    let reason = call.values.value("reason");
    if (undo && (lesson || reason.is_some()))
        || (!lesson
            && ["approve", "when", "path", "tool", "supersedes"]
                .iter()
                .any(|k| call.values.given(k)))
    {
        return Err(invalid(
            "Use --undo alone, and scope or approve only with --lesson",
        ));
    }
    let previous = prior.filter(|_| lesson).and_then(|m| m.text("mark"));
    let reason = reason
        .or(previous)
        .unwrap_or(if failure { "wrong" } else { "not-right" });
    if !log::MARKS.contains(&reason) || (lesson && reason == "helpful") {
        return Err(invalid(
            "Choose helpful, wrong, irrelevant or outdated. Only corrections can become lessons",
        ));
    }
    let mark = (!undo).then_some(reason);
    let mut data = json!({"moment":moment,"mark":mark});
    let mut row =
        json!({"session":session,"project":project,"status":"marked","moment":moment,"mark":mark});
    let append = |row: Value| {
        log::try_append(
            Path::new(&dir),
            row.as_object().unwrap().clone(),
            Some(version),
            || Some(()),
        )
        .ok_or_else(|| Failure::internal("Could not record Impact feedback"))
    };
    if context::agent().is_some() && (lesson || prior.is_some_and(|m| m.text("lesson").is_some())) {
        return Err(invalid("Only a person can remember or clear a lesson"));
    }
    if !lesson {
        append(row).map_err(|e| e.answer(json))?;
        let text = if undo {
            format!("cleared the mark on {moment}")
        } else {
            format!("marked {moment} {}", reason.replace('-', " "))
        };
        return Ok(say_data(json, &data, &text));
    }
    if !moment
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
        || moment.len() > 64
    {
        return Err(invalid("Invalid lesson source"));
    }
    let project = row["project"].as_str().unwrap_or_default().to_owned();
    let sessions = context::path_of(call, "sessions");
    if !lessons::can_remember(
        Path::new(&sessions),
        row["session"].as_str(),
        &project,
        &mut Default::default(),
    ) {
        return Err(invalid("This conversation is not eligible for lessons"));
    }
    let config = crate::profile::config::loaded(call)?;
    let vault = config["vault"].as_str().unwrap_or_default();
    let mut draft = lessons::draft(call, &project).map_err(invalid)?;
    if save::Redactor::of(&config).whole(call.flag("lesson").trim()) != call.flag("lesson").trim() {
        return Err(invalid("Leave out home paths and secrets"));
    }
    if failure {
        row["failure"] = json!(moment);
    }
    if let Some(older) = call.values.value("supersedes") {
        let previous = lessons::latest(&history).map(|(_, m)| m).find(|m| {
            m.text("lesson") == Some(older)
                && m.text("project") == Some(project.as_str())
                && lessons::current(vault, m).is_some()
        });
        if reason != "outdated" || !notes.iter().any(|n| n == older) || previous.is_none() {
            return Err(invalid(
                "Only the outdated lesson on this Moment can be replaced",
            ));
        }
        draft["supersedes"] = json!(older);
        if let Some(id) = previous.and_then(|m| m.text("failure")) {
            row["failure"] = json!(id);
        }
    }
    if !call.values.given("approve") {
        return Ok(say_data(
            json,
            &json!({"preview":draft}),
            &format!("Preview {draft}"),
        ));
    }
    for key in ["when", "path", "tool"] {
        if let Some(value) = draft.get(key) {
            row[key] = value.clone();
        }
    }
    let title = format!("Impact lesson {moment}");
    let scope = |key: &str| draft[key].as_str().unwrap_or("any");
    let rationale = format!(
        "Impact {moment} ({reason}). Task words: {}. Path: {}. Tool: {}.",
        scope("when"),
        scope("path"),
        scope("tool")
    );
    if !log::can_append_impact(Path::new(&dir)) {
        return Err(Failure::internal("Could not record Impact feedback").answer(json));
    }
    let saved = save::lesson(call, &project, &title, &rationale, |path| {
        let (text, digest) =
            decision::lesson(vault, &project, path, moment).map_err(Failure::usage)?;
        if draft["lesson"] != text {
            return Err(Failure::usage(
                "The saved decision differs from the preview. It was not activated",
            ));
        }
        row["lesson"] = json!(path);
        row["digest"] = json!(digest);
        append(row)
    })?;
    data["lesson"] = json!(saved.path);
    Ok(crate::receipts::write::recorded(
        json,
        data,
        &format!("Remembered {}", saved.path),
        saved.recorded,
    ))
}
