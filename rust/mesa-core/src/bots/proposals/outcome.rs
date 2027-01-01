//! What became of a proposal, told to its bot as a report and kept as a receipt.

use std::path::Path;

use serde_json::{Value, json};

use crate::bots::crew::{Crew, is_home, is_over, is_separate};
use crate::bots::note::Recorded;
use crate::bots::proposals::summary::summary;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::reports::ledger;
use crate::reports::prompt::PROPOSAL;
use crate::shared::text::untrusted::short;

/// The longest a proposal's words run in a report.
const WORDS: usize = 300;

/// What its bot reads of `proposal` once it is answered or expired.
fn words(proposal: &Value) -> String {
    let what = short(&summary(proposal), WORDS).unwrap_or_default();
    let outcome = match proposal["state"].as_str() {
        Some("applied") => "was applied by the person".to_owned(),
        Some("undone") => {
            "was undone by the person: what it changed is as it was before".to_owned()
        }
        Some("declined") => "was declined by the person".to_owned(),
        _ => "expired with no answer".to_owned(),
    };
    let answer = proposal["answer"].as_str();
    let answer = answer.map_or(String::new(), |why| format!(": {why}"));
    format!(
        "{PROPOSAL}{} ({what}) {outcome}{answer}.",
        proposal["id"].as_str().unwrap_or_default()
    )
}

/// The outcome of `proposal` added to the report ledger, for the session that proposed it while that
/// has not ended and is no separate chat, else for its bot's Home; why not, when it could not be.
pub(crate) fn tell(call: &Call, proposal: &Value) -> Result<(), String> {
    let unkept = || "its bot could not be told: the report was not kept".to_owned();
    let crew = Crew::load(call).map_err(|failure| failure.message)?;
    let bots = store::list(call).map_err(|failure| failure.message)?;
    let bot = store::by_id(&bots, &proposal["bot"]);
    let by = proposal["session"].as_str().unwrap_or_default();
    let session = bot
        .and_then(|b| {
            let name = b["name"].as_str()?;
            let asker = crew.asker(name, by).filter(|r| !is_separate(r));
            asker.or_else(|| crew.home(name))
        })
        .map_or(&proposal["session"], |r| &r["id"]);
    let id = proposal["id"].as_str().unwrap_or_default();
    let at = &proposal["answeredAt"];
    let report = json!({
        "id": format!("proposal:{id}:{}", at.as_str().unwrap_or_default()),
        "parent": session,
        "child": session,
        "childName": format!("proposal {id}"),
        "kind": "gate",
        "at": at,
        "message": words(proposal),
        "option": proposal["state"],
        "proposal": id,
        "bot": proposal["bot"],
    });
    changed(call, |pending| ledger::add_report(&pending, report)).ok_or_else(unkept)
}

/// The outcomes `bot` has not read yet, for its new Home `session` to read, but for those another
/// session of it that has not ended waits for.
pub(crate) fn follow(call: &Call, bot: &Value, session: &str) {
    let file = crate::profile::context::path_of(call, "reports");
    if !Path::new(&file).exists() {
        return;
    }
    let Ok(crew) = Crew::load(call) else {
        return;
    };
    let waits = |id: &Value| {
        let record = id.as_str().and_then(|id| crew.record(id));
        record.is_some_and(|r| !is_over(r) && !is_home(r) && !is_separate(r))
    };
    // A ledger that does not read loses the Home only these reports.
    let _ = changed(call, |mut pending| {
        for report in &mut pending {
            if report.get("proposal").is_some()
                && report["bot"] == bot["id"]
                && !waits(&report["parent"])
            {
                report["parent"] = json!(session);
                report["child"] = json!(session);
            }
        }
        pending
    });
}

fn changed(call: &Call, change: impl FnOnce(Vec<Value>) -> Vec<Value>) -> Option<()> {
    let file = crate::profile::context::path_of(call, "reports");
    ledger::change(Path::new(&file), |mut state| {
        let pending = state["pending"].as_array().cloned().unwrap_or_default();
        state["pending"] = Value::Array(change(pending));
        Some((state, ()))
    })?
    .ok()
}

/// The receipt of a change the person made by answering `proposal` of the bot `name`.
pub(crate) fn receipt(call: &Call, name: &str, proposal: &Value) -> Recorded {
    let verb = match proposal["state"].as_str() {
        Some("undone") => "undid",
        _ => "applied",
    };
    let what = short(&summary(proposal), WORDS).unwrap_or_default();
    let action = crate::receipts::write::Action {
        kind_type: "action",
        kind: "answer",
        summary: format!(
            "The person {verb} {name}'s proposal {}: {what}",
            proposal["id"].as_str().unwrap_or_default()
        ),
        inputs: json!({"bot": name, "proposal": proposal["id"], "kind": proposal["kind"], "by": "person"}),
        outputs: json!({"state": proposal["state"], "from": proposal["from"], "to": proposal["to"]}),
        ..Default::default()
    };
    crate::receipts::write::record(call, action).unwrap_or_else(|| {
        let warning = "no receipt: it could not be written".to_owned();
        (Value::Null, Some(warning))
    })
}
