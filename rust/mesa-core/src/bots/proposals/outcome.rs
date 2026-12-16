//! What became of a proposal, told to its bot as a report and kept as a receipt.

use std::path::Path;

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::bots::note::Recorded;
use crate::bots::proposals::kinds;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::reports::delivery::PROPOSAL;
use crate::reports::ledger;
use crate::shared::untrusted::short;

/// The longest a proposal's words run in a report.
const WORDS: usize = 300;

/// What its bot reads of `proposal` once it is answered or expired.
fn words(proposal: &Value) -> String {
    let what = short(&kinds::summary(proposal), WORDS).unwrap_or_default();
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

/// The outcome of `proposal` added to the report ledger, for its bot's Home, else for the session
/// that proposed it; why not, when it could not be.
pub(crate) fn tell(call: &Call, proposal: &Value) -> Result<(), String> {
    let unkept = || "its bot could not be told: the report was not kept".to_owned();
    let crew = Crew::load(call).map_err(|failure| failure.message)?;
    let bots = store::list(call).map_err(|failure| failure.message)?;
    let bot = bots.iter().find(|b| b["id"] == proposal["bot"]);
    let home = bot
        .and_then(|b| crew.home(b["name"].as_str()?))
        .map_or(&proposal["session"], |home| &home["id"]);
    let id = proposal["id"].as_str().unwrap_or_default();
    let at = &proposal["answeredAt"];
    let report = json!({
        "id": format!("proposal:{id}:{}", at.as_str().unwrap_or_default()),
        "parent": home,
        "child": home,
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

/// The outcomes `bot` has not read yet, for its new Home `session` to read.
pub(crate) fn follow(call: &Call, bot: &Value, session: &str) {
    let file = crate::profile::context::path_of(call, "reports");
    if !Path::new(&file).exists() {
        return;
    }
    // A ledger that does not read loses the Home only these reports.
    let _ = changed(call, |mut pending| {
        for report in &mut pending {
            if report.get("proposal").is_some() && report["bot"] == bot["id"] {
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
    let what = short(&kinds::summary(proposal), WORDS).unwrap_or_default();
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
