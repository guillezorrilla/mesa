//! `mesa advisor answer` and `go`: what the advisor or the person says to a question, a
//! plan or a pull request it passed on, and how that reaches the session that asked.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::advisor::command::shown;
use crate::bots::advisor::pass::said;
use crate::bots::advisor::{hold, link, pull, store};
use crate::bots::crew::Crew;
use crate::bots::store as bots;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::sessions::input::send;

const ANSWER_CHARS: usize = 2_000;
const REASON_CHARS: usize = 1_000;

pub(super) fn usage(message: impl Into<String>) -> Failure {
    Failure::new("usage", message)
}

pub(super) fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// Refuses `what` from inside a session.
pub(super) fn persons(what: &str) -> Result<(), Failure> {
    match crate::profile::context::window_id() {
        None => Ok(()),
        Some(_) => Err(usage(format!(
            "{what} is the person's, from their own terminal or the app"
        ))),
    }
}

/// What of `entry` the answer `given` is: `go` or `change` for a plan.
fn state_of(entry: &Value, given: &str) -> Result<&'static str, Failure> {
    match (text(entry, "kind"), given) {
        (store::PLAN, "go") => Ok("go"),
        (store::PLAN, "change") => Ok("change"),
        (store::PLAN, _) => Err(usage(
            "a plan gets go, or change with --because \"<each change to make>\"",
        )),
        _ => Ok("answered"),
    }
}

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    let entry = store::get(call, call.arg("id"))?;
    match crate::profile::context::window_id() {
        Some(_) => advisors(call, &entry),
        None => by_person(call, &entry),
    }
}

/// The advisor's own answer, or what it leaves to the person.
fn advisors(call: &Call, entry: &Value) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    let crew = Crew::load(call)?;
    let id = text(entry, "id");
    let advisor = link::caller(call, &crew)?.filter(|advisor| advisor["id"] == entry["advisor"]);
    let advisor =
        advisor.ok_or_else(|| usage(format!("{id} is for its advisor or the person to answer")))?;
    if entry["kind"] == store::PULL {
        return Err(usage(
            "a pull request gets its verdict with mesa advisor record",
        ));
    }
    let given = said(
        &config,
        "an answer",
        call.one("answer").unwrap_or_default(),
        ANSWER_CHARS,
    )?;
    let state = state_of(entry, &given)?;
    let because = call.values.value("because").unwrap_or_default();
    let because = said(&config, "the reason (--because)", because, REASON_CHARS)?;
    let own = crate::profile::context::window_id().unwrap_or_default();
    let reviewer = crew.record(&own).map(|r| pull::runner(&config, &crew, r));
    let leaves = call.values.given("person");
    let settled = store::settle(call, &entry["id"], store::waits, |entry| {
        entry["state"] = json!(if leaves { "needs-you" } else { state });
        entry[if leaves { "recommendation" } else { "answer" }] = json!(given);
        entry["reason"] = json!(because);
        if let Some(reviewer) = reviewer {
            entry["reviewer"] = reviewer;
        }
    })?;
    let settled = settled.ok_or_else(|| {
        usage(format!(
            "{id} does not wait for you any more: it is {}",
            text(entry, "state")
        ))
    })?;
    let name = text(&advisor, "name");
    let prompt = match leaves {
        true => format!(
            "[mesa] {name} left your {} {id} to the person. End your turn; their answer is your next prompt.",
            noun(entry)
        ),
        false => prompt(name, &settled),
    };
    let warning = match leaves {
        // Only the one that may change nothing meanwhile has to know.
        true if entry["kind"] != store::PLAN => None,
        _ => deliver(call, &settled, &prompt, !leaves)?,
    };
    let said = match leaves {
        true => format!("{id} waits for the person"),
        false => format!(
            "{id} is {state}; {} has it",
            text(&entry["author"], "session")
        ),
    };
    Ok(told(call, &settled, said, warning))
}

pub(super) fn noun(entry: &Value) -> &'static str {
    match entry["kind"].as_str() {
        Some(store::PLAN) => "plan",
        Some(store::PULL) => "pull request",
        _ => "question",
    }
}

/// The person's answer, which needs no reason.
fn by_person(call: &Call, entry: &Value) -> Result<ExitCode, Failure> {
    let config = crate::profile::config::opened(call)?;
    let id = text(entry, "id");
    let given = match call.one("answer") {
        Some(given) => Some(said(&config, "an answer", given, ANSWER_CHARS)?),
        // What a pull request needs may be no words, but a merge.
        None if entry["kind"] == store::PULL => None,
        None => {
            return Err(usage(format!(
                "say the answer: mesa advisor answer {id} \"<answer>\""
            )));
        }
    };
    let because = match call.values.value("because") {
        Some(because) => Some(said(
            &config,
            "the reason (--because)",
            because,
            REASON_CHARS,
        )?),
        None => None,
    };
    let state = state_of(entry, given.as_deref().unwrap_or_default())?;
    if state == "change" && because.is_none() {
        return Err(usage(
            "say what to change: --because \"<each change to make>\"",
        ));
    }
    let open = |entry: &Value| {
        store::waits(entry) && entry["kind"] != store::PULL || store::needs_person(entry)
    };
    let settled = store::settle(call, &entry["id"], open, |entry| {
        if entry["kind"] != store::PULL {
            entry["state"] = json!(state);
            entry["reason"] = json!(because.unwrap_or_default());
            if entry["reason"] == ""
                && let Some(entry) = entry.as_object_mut()
            {
                entry.shift_remove("reason");
            }
        }
        if let Some(given) = &given {
            entry["answer"] = json!(given);
        }
        entry["person"] = json!(crate::shared::state::now_iso());
    })?;
    let settled = settled.ok_or_else(|| {
        usage(format!(
            "{id} is settled already; mesa advisor correct {id} \"<what is right>\" corrects it"
        ))
    })?;
    let warning = match &given {
        Some(_) => deliver(call, &settled, &prompt("The person", &settled), true)?,
        None => None,
    };
    let said = match &given {
        Some(_) => format!("answered {id}"),
        None => format!("{id} is settled"),
    };
    Ok(told(call, &settled, said, warning))
}

/// `mesa advisor go`: the person's go for a session, whatever its plan waits for.
pub(crate) fn go(call: &Call) -> Result<ExitCode, Failure> {
    persons("a go for a session")?;
    let id = call.arg("session");
    let config = crate::profile::config::opened(call)?;
    let crew = Crew::load(call)?;
    let record = crew.record(id);
    let record = record.ok_or_else(|| Failure::new("not_found", format!("no session {id}")))?;
    let link = link::of_session(call, &crew, id)?.filter(|link| link.holds("plan"));
    let link = link.ok_or_else(|| {
        usage(format!(
            "session {id} needs no go: no advisor checks its plan"
        ))
    })?;
    let now = crate::shared::state::now_iso();
    let all = store::list_all(call)?;
    let open = all.iter().rev().find(|e| {
        e["kind"] == store::PLAN
            && e["author"]["session"] == id
            && (store::waits(e) || store::needs_person(e))
    });
    let settled = match open {
        Some(open) => {
            let still = |e: &Value| store::waits(e) || store::needs_person(e);
            store::settle(call, &open["id"], still, |entry| {
                entry["state"] = json!("go");
                entry["person"] = json!(now);
            })?
        }
        None => None,
    };
    let settled = match settled {
        Some(settled) => settled,
        None => store::put(
            call,
            json!({"kind": store::PLAN, "advisor": link.advisor["id"], "project": record["project"],
                "state": "go", "person": now, "author": pull::runner(&config, &crew, record)}),
        )?,
    };
    let warning = deliver(call, &settled, &prompt("The person", &settled), true)?;
    Ok(told(
        call,
        &settled,
        format!("session {id} has your go"),
        warning,
    ))
}

/// What the session that asked reads of the settled `entry`.
fn prompt(who: &str, entry: &Value) -> String {
    let id = text(entry, "id");
    let reason = text(entry, "reason");
    let because = match reason.is_empty() {
        true => String::new(),
        false => format!("\nWhy: {reason}"),
    };
    match (text(entry, "kind"), text(entry, "state")) {
        (store::PLAN, "go") => format!(
            "[mesa] {who} gave your plan {id} the go: carry it out. A new goal, or another plan, needs mesa advisor plan again.{because}"
        ),
        (store::PLAN, _) => format!(
            "[mesa] {who} asks for changes to your plan {id}:\n{reason}\nSend the changed plan with mesa advisor plan."
        ),
        (store::PULL, _) => format!(
            "[mesa] {who} on PR #{} ({}): {}",
            entry["pr"],
            text(entry, "url"),
            text(entry, "answer")
        ),
        _ => format!(
            "[mesa] {who} answers your question {id}:\n{}{because}",
            text(entry, "answer")
        ),
    }
}

/// `prompt` typed into the session that asked, which works again when that was `all` it waited for;
/// a warning when it could not be.
pub(super) fn deliver(
    call: &Call,
    entry: &Value,
    prompt: &str,
    all: bool,
) -> Result<Option<String>, Failure> {
    let crew = Crew::load(call)?;
    let asker = crew.heir(text(&entry["author"], "session"));
    let flags = send::Flags {
        asks: true,
        ..Default::default()
    };
    let why = match send::sent_with(call, asker, prompt, None, flags) {
        Some(Ok(sent)) => {
            if all {
                hold::unmark(call, asker)?;
            }
            return Ok(sent.warning);
        }
        Some(Err(send::Refused::Failed(failure))) => failure.message,
        None => "it does not read".to_owned(),
    };
    Ok(Some(format!("session {asker} was not told: {why}")))
}

pub(super) fn told(call: &Call, entry: &Value, said: String, warning: Option<String>) -> ExitCode {
    let mut data = shown(entry, &bots::list(call).unwrap_or_default());
    let mut said = said;
    if let Some(warning) = warning {
        said.push_str(&format!("\nwarning: {warning}"));
        data["warning"] = json!(warning);
    }
    say_data(call.json, &data, &said)
}
