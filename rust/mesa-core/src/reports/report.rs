//! `mesa report` (report-delivery.ts `report` and `ask`, the CLI's commands/report.ts): a worker's
//! own news for the session that started it, `done`, `failed` or `blocked` with the files it
//! names and a details file, or a `question` with a short id its answer names; pending in the
//! reports ledger with Mesa's other child reports.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::reports::ledger;
use crate::shared::text::untrusted::short;

/// reports.ts MESSAGE_CHARS, REPORT_CHARS, MAX_FILES, PATH_CHARS.
const MESSAGE_CHARS: usize = 2_000;
pub(crate) const REPORT_CHARS: usize = 600;
const MAX_FILES: usize = 20;
const PATH_CHARS: usize = 200;

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(reported(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

fn reported(call: &Call) -> Result<ExitCode, Failure> {
    let kind = call.arg("kind");
    let text = call.arg("text");
    let child = reporting_child(call)?;
    let file = crate::profile::context::path_of(call, "reports");
    let file = Path::new(&file);
    let at = crate::shared::state::now_iso();
    let lost = || Failure::internal("the report does not fit its schema");
    let name = ledger::name_of(&Value::Object(child.clone())).ok_or_else(lost)?;
    let (id, parent) = (
        child["id"].as_str().unwrap_or_default().to_owned(),
        child
            .get("parent")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    );
    if call.values.given("evidence") && !matches!(kind, "done" | "failed") {
        return Err(Failure::new(
            "usage",
            "attach evidence to a done or failed report",
        ));
    }
    if kind == "question" {
        if crate::shared::formats::schema::js_trim(text).is_empty() {
            return Err(Failure::new("usage", "say what you want to ask"));
        }
        let written = ledger::change(file, |mut state| {
            let taken: Vec<String> = state["questions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|q| q["id"].as_str().map(str::to_owned))
                .collect();
            let draw = || {
                let id = crate::sessions::window::tmux::view_id().unwrap_or_default();
                format!("q-{}", &id[id.len().saturating_sub(4)..])
            };
            // Four characters a person can type; a clash draws again, then takes eight.
            let mut qid = draw();
            for _ in 0..8 {
                if !taken.contains(&qid) {
                    break;
                }
                qid = draw();
            }
            if taken.contains(&qid) {
                qid = format!(
                    "q-{}",
                    crate::sessions::window::tmux::view_id().unwrap_or_default()
                );
            }
            let question = json!({"id": qid, "parent": parent, "child": id, "childName": name,
                "text": short(text, MESSAGE_CHARS)?, "at": at});
            let report = json!({"id": format!("{id}:question:{qid}"), "parent": parent,
                "child": id, "childName": name, "at": at, "kind": "question",
                "message": question["text"], "question": qid});
            let pending = state["pending"].as_array().cloned().unwrap_or_default();
            state["pending"] = Value::Array(ledger::add_report(&pending, report.clone()));
            state["questions"].as_array_mut()?.push(question.clone());
            ledger::with_latest(state["latest"].as_object_mut()?, &report);
            Some((state, question))
        });
        let question = written_or(written, file)?;
        let text = format!(
            "asked {} question {}; end your turn, the answer comes as your next prompt",
            question["parent"].as_str().unwrap_or_default(),
            question["id"].as_str().unwrap_or_default()
        );
        return Ok(say_data(call.json, &json!({"question": question}), &text));
    }
    if crate::shared::formats::schema::js_trim(text).is_empty() {
        return Err(Failure::new("usage", "say what you did, found, and left"));
    }
    let details = match call.values.value("details") {
        Some(d) => Some(crate::shared::state::absolute(d)?),
        None => None,
    };
    if let Some(d) = &details
        && !std::fs::metadata(d).is_ok_and(|m| m.is_file())
    {
        return Err(Failure::new("usage", format!("no details file at {d}")));
    }
    // commaList: each name trimmed, the empty ones dropped.
    let files: Vec<String> = call
        .values
        .value("files")
        .map(|f| {
            f.split(',')
                .map(|f| crate::shared::formats::schema::js_trim(f).to_owned())
                .filter(|f| !f.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let mut report = Map::new();
    report.insert("id".into(), json!(format!("{id}:{kind}:{at}")));
    report.insert("parent".into(), json!(parent));
    report.insert("child".into(), json!(id));
    report.insert("childName".into(), json!(name));
    report.insert("kind".into(), json!(kind));
    report.insert("at".into(), json!(at));
    report.insert(
        "message".into(),
        json!(short(text, REPORT_CHARS).ok_or_else(lost)?),
    );
    if kind != "blocked" {
        let outcome = if kind == "done" {
            "succeeded"
        } else {
            "failed"
        };
        report.insert("outcome".into(), json!(outcome));
    }
    if !files.is_empty() {
        let files: Vec<Value> = files
            .iter()
            .take(MAX_FILES)
            .filter_map(|f| short(f, PATH_CHARS).map(Value::String))
            .collect();
        report.insert("files".into(), Value::Array(files));
    }
    if let Some(d) = details {
        report.insert("details".into(), json!(d));
    }
    if let Some(raw) = call.values.value("evidence") {
        let results = crate::tasks::criteria::prepare(call, None, raw)?;
        report.insert("task".into(), results["task"].clone());
        report.insert("evidence".into(), results["evidence"].clone());
    }
    let mut report = Value::Object(report);
    if kind == "done" {
        use crate::bots::advisor::review::hold::{Report, taken};
        report = match taken(call, &child, text, report)? {
            Report::Goes(report) => report,
            Report::Waits(said) => return Ok(say_data(call.json, &json!({"waits": said}), &said)),
        };
    }
    // Before the report settles it: an item handed over meanwhile has news for who has it now.
    if kind != "blocked" {
        crate::bots::items::hand::pass_on(call, &id, kind, text);
    }
    kept(call, &report, true)?;
    let outcome = report["outcome"]
        .as_str()
        .map(|o| format!(" ({o})"))
        .unwrap_or_default();
    let text = format!("reported {kind}{outcome} to {parent}");
    Ok(say_data(call.json, &json!({"report": report}), &text))
}

/// `report` kept as what its child said last, in the place of what it said before; `pending` for its
/// parent too.
pub(crate) fn kept(call: &Call, report: &Value, pending: bool) -> Result<(), Failure> {
    let file = crate::profile::context::path_of(call, "reports");
    let file = Path::new(&file);
    let written = ledger::change(file, |mut state| {
        let child = &report["child"];
        let previous = &state["explicit"][child.as_str()?];
        if let Err(failure) = crate::tasks::criteria::before_replacing(call, previous, report) {
            return Some((state, Err(failure)));
        }
        let mut explicit = report.clone();
        // A follow-up can finish while the original task still awaits its advisor.
        if let Some(held) = previous["heldTask"].as_str()
            && report["task"] != held
            && report.get("heldTask").is_none()
        {
            let dir = crate::profile::context::path_of(call, "sessions");
            if let Some(worker) =
                crate::sessions::record::store::get(Path::new(&dir), child.as_str()?)
                && worker.get("task").is_some_and(|id| id != held)
            {
                explicit["heldTask"] = json!(held);
            }
        }
        if pending {
            let waiting: Vec<Value> = state["pending"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| {
                    r["child"] != *child
                        || !(ledger::is_explicit(&r["kind"]) || r["kind"] == "finished")
                })
                .cloned()
                .collect();
            state["pending"] = Value::Array(ledger::add_report(&waiting, report.clone()));
        }
        state["explicit"]
            .as_object_mut()?
            .insert(child.as_str()?.to_owned(), explicit);
        ledger::with_latest(state["latest"].as_object_mut()?, report);
        Some((state, Ok(())))
    });
    written_or(written, file)?
}

/// The ledger's change, or its error.
pub(crate) fn written_or<R>(written: Option<Result<R, String>>, file: &Path) -> Result<R, Failure> {
    match written {
        Some(Ok(r)) => Ok(r),
        Some(Err(message)) => Err(Failure::new("invalid_config", message)),
        None => Err(crate::profile::fresh::unchanged(file)),
    }
}

/// `reportingChild`: the caller's session with the parent it reports to now, or why not.
fn reporting_child(call: &Call) -> Result<Map<String, Value>, Failure> {
    let dir = crate::profile::context::path_of(call, "sessions");
    let profile = crate::profile::context::current(call);
    let (session, in_window) = crate::sessions::record::store::caller(&profile, Path::new(&dir))
        .ok_or_else(|| Failure::internal(format!("{dir}: a session record does not read")))?;
    let Some(mut child) = session else {
        let message = if in_window {
            "this Mesa window's session is not in this profile"
        } else {
            "mesa report runs inside a worker session started by another; this is no Mesa window"
        };
        return Err(Failure::new("usage", message));
    };
    let records: Vec<Value> = crate::sessions::record::store::readable(Path::new(&dir))
        .unwrap_or_default()
        .into_iter()
        .map(Value::Object)
        .collect();
    let id = child["id"].as_str().unwrap_or_default().to_owned();
    let parent = crate::sessions::board::successors::parent_now(&records, &id).or_else(|| {
        child
            .get("parent")
            .and_then(Value::as_str)
            .map(str::to_owned)
    });
    let Some(parent) = parent else {
        return Err(Failure::new(
            "usage",
            format!("session {id} has no parent to report to"),
        ));
    };
    child.insert("parent".into(), json!(parent));
    Ok(child)
}
