//! One flat list of conversations, so a reader never has to recurse into untrusted data.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use super::bundle::{self, Made, Parts};
use super::clean::Cleaner;
use super::scope::Scope;
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::shared::formats::js_json::str_of;

pub(super) fn make(call: &Call, scope: &Scope, parts: &Parts) -> Result<Made, ExitCode> {
    let config = crate::profile::config::loaded(call)?;
    let clean = Cleaner::new(
        crate::profile::context::home(),
        crate::profile::config::secrets(&config),
    );
    let mut made = bundle::make(call, &scope.root, parts, &clean, false)?;
    if scope.crew.is_empty() {
        return Ok(made);
    }
    let file = crate::profile::context::path_of(call, "reports");
    let reports = crate::reports::ledger::read(Path::new(&file))
        .and_then(Result::ok)
        .ok_or_else(|| Failure::usage("cannot read the crew's reports").answer(call.json))?
        .unwrap_or_default();
    let mut crew = Vec::new();
    let mut bytes = made.bundle.to_string().len();
    let mut warnings = Vec::from_iter(made.warning.take());
    for (record, parent) in &scope.crew {
        let child = bundle::make(call, record, parts, &clean, true)?;
        let mut session = child.bundle;
        session["parent"] = json!(parent);
        let id = str_of(record, "id");
        let report = reports["latest"]
            .get(id)
            .unwrap_or(&reports["explicit"][id]);
        if let Some(message) = report["message"].as_str() {
            session["report"] = json!({"kind":report["kind"], "message":clean.cut(message)});
        }
        if let Some(warning) = child.warning {
            warnings.push(format!("{id} {warning}"))
        }
        made.all_turns += child.all_turns;
        made.max_turns = made.max_turns.max(child.max_turns);
        // Stop before retaining an entire tree of large transcripts and patches.
        bytes += session.to_string().len();
        if bytes > super::UNPACKED_MAX {
            return Err(Failure::usage("the session and crew exceed 20 MB unpacked: leave out diffs with --no-diff or older turns with --last <turns>")
                .with(json!({"reason":"too_large","maxTurns": made.max_turns})).answer(call.json));
        }
        crew.push(session);
    }
    made.warning = (!warnings.is_empty()).then(|| warnings.join("\n"));
    made.bundle["crew"] = Value::Array(crew);
    made.replaced = clean.replaced();
    Ok(made)
}
