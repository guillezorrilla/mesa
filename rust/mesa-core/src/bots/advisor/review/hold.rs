//! A `done` report on a pull request kept from its parent until the advisor of its bot gives a verdict,
//! and let go with it.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::bots::advisor::link::{self, Link};
use crate::bots::advisor::questions::reach;
use crate::bots::advisor::questions::reply::typed;
use crate::bots::advisor::review::pull;
use crate::bots::advisor::store;
use crate::bots::crew::Crew;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::reports::ledger;
use crate::sessions::input::send;
use crate::shared::formats::js_json::str_of;
use crate::shared::text::untrusted::short;

/// What becomes of a `done` report.
pub(crate) enum Report {
    /// It goes to its parent, with the verdict in it when there is one.
    Goes(Value),
    /// It waits; what the session is told.
    Waits(String),
}

/// `report` with what `advisor` said of its pull request after its message.
fn with_verdict(mut report: Value, advisor: &str, review: &Value) -> Value {
    let said = match str_of(review, "state") {
        "signed-off" => format!("signed off by {advisor}"),
        "needs-you" => format!("{advisor}: needs you"),
        _ => format!("not done: {advisor} asked for changes"),
    };
    let why = store::why(review).join("; ");
    let verdict = format!("PR #{} {said}. {why}", review["pr"]);
    let message = format!("{}\n{verdict}", str_of(&report, "message"));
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
    let id = str_of(&child, "id");
    let link = link::of_session(call, &crew, id)?.filter(|link| link.holds("pull-request"));
    let Some(Link { advisor, .. }) = link else {
        return Ok(Report::Goes(report));
    };
    let project = str_of(&child, "project");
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
    let name = str_of(&advisor, "name").to_owned();
    let unsigned = |mut report: Value, why: &str| {
        let number = crate::shared::formats::js_json::number_text(number);
        let message = str_of(&report, "message");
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
        return Err(Failure::usage(message));
    }
    let all = store::list_all(call)?;
    if let Some(last) = store::last(&all, project, number).filter(|last| pull.judged(last)) {
        if last["state"] == "changes" {
            let message = format!(
                "{name} asked for changes to this commit of {}: {}. Push them, then report again",
                pull.named(),
                str_of(last, "reason")
            );
            return Err(Failure::usage(message));
        }
        return Ok(Report::Goes(with_verdict(report, &name, last)));
    }
    let mut report = report;
    let waiting = format!("waits for {name} to sign off PR #{number}");
    if let Some(last) = store::last(&all, project, number).filter(|last| store::waits(last)) {
        if last["author"]["session"] != child["id"] {
            let reason = format!("session {} reported on it since", str_of(&child, "id"));
            let_go(call, last, &reason)?;
        } else if last["report"].get("evidence").is_some() && report.get("evidence").is_none() {
            // A repeat cannot replace a held check, nor can a new assignment inherit it.
            if child
                .get("task")
                .is_some_and(|id| id != &last["report"]["task"])
            {
                return Err(Failure::usage(format!(
                    "the previous task {waiting}; report this follow-up after the verdict"
                )));
            }
            // Reinstall the hold and notify the advisor even if the earlier delivery failed.
            report = last["report"].clone();
        }
    }
    let config = crate::profile::config::opened(call)?;
    let author = pull::runner(&config, &crew, &child);
    let mut review = pull.review(&advisor, &author, "waiting");
    review["report"] = report.clone();
    let review = store::put(call, review)?;
    waits(call, &child, &review, &waiting)?;
    let whose = crew.bot_of(id).map(|bot| format!("{bot}'s session"));
    let asks = format!(
        "[mesa] {} {id} reports {} done, and the report waits for your verdict. Run mesa advisor check {} --project {project} and do what it says.",
        whose.as_deref().unwrap_or("Session"),
        pull.named(),
        review["pr"],
    );
    if let Some(why) = reach::asked(call, &advisor, &asks)? {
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
    let id = str_of(child, "id");
    let name = ledger::name_of(child).unwrap_or_else(|| id.to_owned());
    let mut mark = json!({"id": format!("{id}:advisor:{}", str_of(entry, "id")), "parent": parent,
        "child": id, "childName": name, "kind": "blocked", "at": entry["at"],
        "advisor": entry["id"], "message": what});
    if entry["report"].get("evidence").is_some() {
        mark["heldTask"] = entry["report"]["task"].clone();
    }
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
    report["id"] = json!(format!("{}:{kind}:{at}", str_of(&report, "child")));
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
    let author = str_of(&review["author"], "session");
    let prompt = format!(
        "[mesa] {advisor} read PR #{} ({}) and asks for changes before it signs it off:\n{}\nPush them, wait for the checks, then report done again.",
        review["pr"],
        str_of(review, "url"),
        str_of(review, "reason")
    );
    let why = match typed(call, author, &prompt, send::Flags::default()) {
        Ok(_) => {
            unmark(call, author, report.and_then(|r| r.get("task")))?;
            return Ok(None);
        }
        Err(why) => why,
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
pub(crate) fn unmark(call: &Call, author: &str, task: Option<&Value>) -> Result<(), Failure> {
    let file = crate::profile::context::path_of(call, "reports");
    let changed = ledger::change(Path::new(&file), |mut state| {
        let explicit = state["explicit"].as_object_mut()?;
        if let Some(previous) = explicit.get(author)
            && previous.get("heldTask") == task
            && (previous.get("advisor").is_some() || task.is_some())
        {
            // A follow-up's outcome must reach its own task before the hold is cleared.
            if let Err(failure) =
                crate::tasks::criteria::before_replacing(call, previous, &Value::Null)
            {
                return Some((state, Err(failure)));
            }
            explicit.shift_remove(author);
        }
        Some((state, Ok(())))
    });
    crate::reports::report::written_or(changed, Path::new(&file))?
}
