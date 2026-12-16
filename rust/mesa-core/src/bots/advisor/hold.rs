//! A `done` report on a pull request kept from its parent until the advisor of its bot gives a verdict,
//! and let go with it.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::bots::advisor::link::{self, Link};
use crate::bots::advisor::{pull, store};
use crate::bots::crew::Crew;
use crate::bots::home;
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

/// `report` with what `advisor` said of its pull request after its message.
fn with_verdict(mut report: Value, advisor: &str, review: &Value) -> Value {
    let said = match text(review, "state") {
        "signed-off" => format!("signed off by {advisor}"),
        "needs-you" => format!("{advisor}: needs you"),
        _ => format!("not done: {advisor} asked for changes"),
    };
    let forced = review["forced"].as_array().into_iter().flatten();
    let mut why: Vec<&str> = forced.filter_map(Value::as_str).collect();
    why.extend(review["reason"].as_str());
    let why = why.join("; ");
    let verdict = format!("PR #{} {said}. {why}", review["pr"]);
    let message = format!("{}\n{verdict}", text(&report, "message"));
    let chars = crate::reports::report::REPORT_CHARS;
    let verdict = short(&verdict, chars).unwrap_or_default();
    report["message"] = json!(short(&message, chars * 2).unwrap_or(verdict));
    report
}

/// What the `done` `report` of session `child` becomes when its bot has an advisor and it is on a pull
/// request; refused while that is not ready, so the session comes back once it is.
pub(crate) fn taken(
    call: &Call,
    child: &Map<String, Value>,
    said: &str,
    report: Value,
) -> Result<Report, Failure> {
    let crew = Crew::load(call)?;
    let child = Value::Object(child.clone());
    let id = text(&child, "id");
    let link = link::of_session(call, &crew, id)?.filter(|link| link.holds("pull-request"));
    let Some(Link { advisor, .. }) = link else {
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
    let name = text(&advisor, "name").to_owned();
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
    let mut review = pull.review(&advisor, &author, "waiting");
    review["report"] = report.clone();
    let review = store::put(call, review)?;
    let waiting = format!("waits for {name} to sign off PR #{}", review["pr"]);
    waits(call, &child, &review, &waiting)?;
    let whose = crew.bot_of(id).map(|bot| format!("{bot}'s session"));
    let asks = format!(
        "[mesa] {} {id} reports {} done, and the report waits for your verdict. Run mesa advisor check {} --project {project} and do what it says.",
        whose.as_deref().unwrap_or("Session"),
        pull.named(),
        review["pr"],
    );
    let asked = match crate::bots::advisor::pass::unable(call, &advisor)? {
        Some(why) => Err(why),
        None => home::asked(call, &name, &asks, send::Flags::default())
            .map_err(|failure| format!("{name} could not be asked: {}", failure.message)),
    };
    if let Err(why) = asked {
        // Nobody signs it off, so it is the person's.
        let reason = format!("{why}, so nobody reviewed it");
        let_go(call, &review, &reason)?;
        return Ok(Report::Waits(format!("reported done; {reason}")));
    }
    Ok(Report::Waits(format!(
        "{name} signs off {} before your parent hears of it: end your turn; if it asks for changes, that is your next prompt",
        pull.named()
    )))
}

/// Marks `child` as one that waits for `entry`: it has spoken, and its task is not over. One that
/// reports to nobody needs no mark.
pub(crate) fn waits(call: &Call, child: &Value, entry: &Value, what: &str) -> Result<(), Failure> {
    let Some(parent) = child["parent"].as_str() else {
        return Ok(());
    };
    let id = text(child, "id");
    let name = ledger::name_of(child).unwrap_or_else(|| id.to_owned());
    let mark = json!({"id": format!("{id}:advisor:{}", text(entry, "id")), "parent": parent,
        "child": id, "childName": name, "kind": "blocked", "at": entry["at"],
        "advisor": entry["id"], "message": what});
    crate::reports::report::kept(call, &mark, false)
}

/// `entry`, which waited, given to the person without its advisor's word: it as it is then, none
/// when it was settled meanwhile.
pub(crate) fn let_go(call: &Call, entry: &Value, reason: &str) -> Result<Option<Value>, Failure> {
    let mut report = None;
    let settled = store::settle(call, &entry["id"], store::waits, |entry| {
        entry["state"] = json!("needs-you");
        entry["reason"] = json!(reason);
        report = entry.as_object_mut().and_then(|s| s.shift_remove("report"));
    })?;
    if let (Some(report), Some(review)) = (&report, &settled) {
        told(call, report, "Mesa", review)?;
    }
    Ok(settled)
}

/// All of `bot` that waits, given to the person: its advisor is no more.
pub(crate) fn let_go_of_bot(call: &Call, bot: &str) -> Result<(), Failure> {
    for review in store::list_all(call)?.iter().filter(|s| store::waits(s)) {
        if review["author"]["bot"] == bot {
            let_go(call, review, "its bot no longer has an advisor")?;
        }
    }
    Ok(())
}

/// The kept `report` sent on to its parent with the verdict `review` of `advisor`.
fn told(call: &Call, report: &Value, advisor: &str, review: &Value) -> Result<(), Failure> {
    let mut report = with_verdict(report.clone(), advisor, review);
    let at = crate::shared::state::now_iso();
    let failed = review["state"] == "changes";
    let kind = if failed { "failed" } else { "done" };
    report["kind"] = json!(kind);
    report["outcome"] = json!(if failed { "failed" } else { "succeeded" });
    report["id"] = json!(format!("{}:{kind}:{at}", text(&report, "child")));
    report["at"] = json!(at);
    crate::reports::report::kept(call, &report, true)
}

/// What the verdict `review` of `advisor` does: the changes go to the session that wrote it, and anything
/// else lets the `report` that waited go to its parent. A warning when the changes reached nobody.
pub(crate) fn decided(
    call: &Call,
    advisor: &str,
    review: &Value,
    report: Option<&Value>,
) -> Result<Option<String>, Failure> {
    let tell = || report.map_or(Ok(()), |report| told(call, report, advisor, review));
    if review["state"] != "changes" {
        return tell().map(|()| None);
    }
    let author = text(&review["author"], "session");
    let prompt = format!(
        "[mesa] {advisor} read PR #{} ({}) and asks for changes before it signs it off:\n{}\nPush them, wait for the checks, then report done again.",
        review["pr"],
        text(review, "url"),
        text(review, "reason")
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
pub(crate) fn unmark(call: &Call, author: &str) -> Result<(), Failure> {
    let file = crate::profile::context::path_of(call, "reports");
    let changed = ledger::change(Path::new(&file), |mut state| {
        let explicit = state["explicit"].as_object_mut()?;
        if explicit
            .get(author)
            .is_some_and(|r| r.get("advisor").is_some())
        {
            explicit.shift_remove(author);
        }
        Some((state, ()))
    });
    crate::reports::report::written_or(changed, Path::new(&file))
}
