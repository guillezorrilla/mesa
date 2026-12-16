//! A `done` report on a pull request kept from its parent until the lead of its bot gives a verdict,
//! and let go with it.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::bots::crew::Crew;
use crate::bots::home;
use crate::bots::signoff::{lead, pull, store};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::reports::ledger;
use crate::sessions::input::send;
use crate::shared::untrusted::short;

/// What becomes of a `done` report.
pub(crate) enum Report {
    /// It goes to its parent, with the verdict in it when there is one.
    Goes(Value),
    /// It waits; what the session is told.
    Waits(String),
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// `report` with what `lead` said of its pull request after its message.
fn with_verdict(mut report: Value, lead: &str, signoff: &Value) -> Value {
    let said = match text(signoff, "state") {
        "signed-off" => format!("signed off by {lead}"),
        "needs-you" => format!("{lead}: needs you"),
        _ => format!("not done: {lead} asked for changes"),
    };
    let forced = signoff["forced"].as_array().into_iter().flatten();
    let mut why: Vec<&str> = forced.filter_map(Value::as_str).collect();
    why.extend(signoff["reason"].as_str());
    let why = why.join("; ");
    let verdict = format!("PR #{} {said}. {why}", signoff["pr"]);
    let message = format!("{}\n{verdict}", text(&report, "message"));
    let chars = crate::reports::report::REPORT_CHARS;
    let verdict = short(&verdict, chars).unwrap_or_default();
    report["message"] = json!(short(&message, chars * 2).unwrap_or(verdict));
    report
}

/// What the `done` `report` of session `child` becomes when its bot has a lead and it is on a pull
/// request; refused while that is not ready, so the session comes back once it is.
pub(crate) fn taken(
    call: &Call,
    child: &Map<String, Value>,
    said: &str,
    report: Value,
) -> Result<Report, Failure> {
    // Most profiles have no bot with a lead.
    if crate::bots::store::list(call)?
        .iter()
        .all(|b| b.get("signoff").is_none())
    {
        return Ok(Report::Goes(report));
    }
    let crew = Crew::load(call)?;
    let child = Value::Object(child.clone());
    let Some((bot, lead)) = lead::of_session(call, &crew, text(&child, "id"))? else {
        return Ok(Report::Goes(report));
    };
    let project = text(&child, "project");
    let Ok(at) = pull::reached(call, project) else {
        return Ok(Report::Goes(report));
    };
    let branch = child["worktree"]["branch"]
        .as_str()
        .or(child["gitBranch"].as_str());
    // Its own branch first: a report may link to another pull request before its own.
    let own = branch.and_then(|branch| pull::open_on(&at, branch));
    let number = own.or_else(|| pull::linked(&at, said));
    let Some(number) = number else {
        return Ok(Report::Goes(report));
    };
    let name = text(&lead, "name").to_owned();
    let unsigned = |mut report: Value, why: &str| {
        let number = crate::shared::js_json::number_text(number);
        let message = text(&report, "message");
        let message = format!("{message}\nPR #{number} is not signed off by {name}: {why}");
        report["message"] = json!(message);
        Ok(Report::Goes(report))
    };
    let pull = match pull::Pull::read(call, project, number) {
        Ok(pull) => pull,
        // With no forge to ask, a worker would be stuck: the report goes, and says what it lacks.
        Err(failure) => return unsigned(report, &failure.message),
    };
    // No verdict can change it any more, and its session can do nothing about that.
    if let Some(state @ ("merged" | "closed")) = pull.detail["state"].as_str() {
        return unsigned(report, &format!("it is {state} already"));
    }
    if let Some(why) = pull.not_ready() {
        let message = format!(
            "{} is not ready for {name} to sign off: {why}. Fix what fails, wait for its checks, then run mesa report done again; mesa report failed or blocked still goes to your parent",
            pull.named()
        );
        return Err(Failure::new("usage", message));
    }
    let all = store::list_all(call)?;
    if let Some(last) = store::last(&all, project, number).filter(|last| pull.judged(last)) {
        if last["state"] == "changes" {
            let message = format!(
                "{name} asked for changes to this commit of {}: {}. Push them, then report again",
                pull.named(),
                text(last, "reason")
            );
            return Err(Failure::new("usage", message));
        }
        return Ok(Report::Goes(with_verdict(report, &name, last)));
    }
    // One report waits for a pull request: that of another session goes to its parent now.
    let other = store::last(&all, project, number)
        .filter(|last| store::waits(last) && last["author"]["session"] != child["id"]);
    if let Some(other) = other {
        let reason = format!("session {} reported on it since", text(&child, "id"));
        let_go(call, other, &reason)?;
    }
    let config = crate::profile::config::opened(call)?;
    let author = pull::runner(&config, &crew, &child);
    let mut signoff = pull.signoff(&lead, &author, "waiting");
    signoff["report"] = report.clone();
    let signoff = store::put(call, signoff)?;
    mark(call, &report, &signoff, &name)?;
    let asks = format!(
        "[mesa] {}'s session {} reports {} done, and the report waits for your verdict. Run mesa bots signoff check {} --project {project} and do what it says.",
        text(&bot, "name"),
        text(&child, "id"),
        pull.named(),
        signoff["pr"],
    );
    let asked = match lead.get("paused") {
        Some(_) => Err(format!("{name} is paused")),
        None => home::asked(call, &name, &asks, send::Flags::default())
            .map_err(|failure| format!("{name} could not be asked: {}", failure.message)),
    };
    if let Err(why) = asked {
        // Nobody signs it off, so it is the person's.
        let reason = format!("{why}, so nobody reviewed it");
        let_go(call, &signoff, &reason)?;
        return Ok(Report::Waits(format!("reported done; {reason}")));
    }
    Ok(Report::Waits(format!(
        "{name} signs off {} before your parent hears of it: end your turn; if it asks for changes, that is your next prompt",
        pull.named()
    )))
}

/// Marks the session of `report` as one that waits: it has spoken, and its task is not over.
fn mark(call: &Call, report: &Value, signoff: &Value, lead: &str) -> Result<(), Failure> {
    let mut waits = report.clone();
    waits["id"] = json!(format!("{}:signoff", text(report, "id")));
    waits["kind"] = json!("blocked");
    waits["signoff"] = signoff["id"].clone();
    waits["message"] = json!(format!(
        "waits for {lead} to sign off PR #{}",
        signoff["pr"]
    ));
    if let Some(waits) = waits.as_object_mut() {
        waits.shift_remove("outcome");
    }
    crate::reports::report::kept(call, &waits, false)
}

/// `signoff`, which waited, given to the person without a verdict of its lead.
pub(crate) fn let_go(call: &Call, signoff: &Value, reason: &str) -> Result<(), Failure> {
    let mut signoff = signoff.clone();
    signoff["state"] = json!("needs-you");
    signoff["reason"] = json!(reason);
    let report = signoff
        .as_object_mut()
        .and_then(|s| s.shift_remove("report"));
    let signoff = store::put(call, signoff)?;
    match report {
        Some(report) => told(call, &report, "Mesa", &signoff),
        None => Ok(()),
    }
}

/// Every pull request of `bot` that waits, given to the person: its lead is no more.
pub(crate) fn let_go_of_bot(call: &Call, bot: &str) -> Result<(), Failure> {
    for signoff in store::list_all(call)?.iter().filter(|s| store::waits(s)) {
        if signoff["author"]["bot"] == bot {
            let_go(call, signoff, "its bot no longer has a lead that signs off")?;
        }
    }
    Ok(())
}

/// The kept `report` sent on to its parent with the verdict `signoff` of `lead`.
fn told(call: &Call, report: &Value, lead: &str, signoff: &Value) -> Result<(), Failure> {
    let mut report = with_verdict(report.clone(), lead, signoff);
    let at = crate::shared::state::now_iso();
    let failed = signoff["state"] == "changes";
    let kind = if failed { "failed" } else { "done" };
    report["kind"] = json!(kind);
    report["outcome"] = json!(if failed { "failed" } else { "succeeded" });
    report["id"] = json!(format!("{}:{kind}:{at}", text(&report, "child")));
    report["at"] = json!(at);
    crate::reports::report::kept(call, &report, true)
}

/// What the verdict `signoff` of `lead` does: the changes go to the session that wrote it, and anything
/// else lets the `report` that waited go to its parent. A warning when the changes reached nobody.
pub(crate) fn decided(
    call: &Call,
    lead: &str,
    signoff: &Value,
    report: Option<&Value>,
) -> Result<Option<String>, Failure> {
    let tell = || report.map_or(Ok(()), |report| told(call, report, lead, signoff));
    if signoff["state"] != "changes" {
        return tell().map(|()| None);
    }
    let author = text(&signoff["author"], "session");
    let prompt = format!(
        "[mesa] {lead} read PR #{} ({}) and asks for changes before it signs it off:\n{}\nPush them, wait for the checks, then report done again.",
        signoff["pr"],
        text(signoff, "url"),
        text(signoff, "reason")
    );
    let sent = send::sent_with(call, author, &prompt, None, send::Flags::default());
    let why = match sent {
        Some(Ok(_)) => {
            unmark(call, author)?;
            return Ok(None);
        }
        Some(Err(send::Refused::Failed(failure))) => failure.message,
        None => "it does not read".to_owned(),
    };
    tell()?;
    let to = match report {
        Some(_) => "its parent was told instead",
        None => "nobody was told",
    };
    Ok(Some(format!(
        "session {author} could not be sent the changes ({why}); {to}"
    )))
}

/// The session `author` works again: what it says next is news.
fn unmark(call: &Call, author: &str) -> Result<(), Failure> {
    let file = crate::profile::context::path_of(call, "reports");
    let changed = ledger::change(Path::new(&file), |mut state| {
        let explicit = state["explicit"].as_object_mut()?;
        if explicit
            .get(author)
            .is_some_and(|r| r.get("signoff").is_some())
        {
            explicit.shift_remove(author);
        }
        Some((state, ()))
    });
    crate::reports::report::written_or(changed, Path::new(&file))
}
