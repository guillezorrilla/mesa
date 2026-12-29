//! `mesa share --out`: a session sealed into a file, whose key is told apart from it.

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use super::audience::Audience;
use super::seal::Key;
use super::seal::sealing::{parts, receipt, sealed};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::receipts::write::{record_or_warn, recorded};
use crate::shared::text::redact;

/// Session `id` sealed into the new file `out`.
pub(super) fn write(
    call: &Call,
    id: &str,
    out: &str,
    scope: &super::seal::scope::Scope,
) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    if call.values.given("expires") || call.values.given("store") {
        let message = "--expires and --store are for a share by link, not a file";
        return Err(refuse(Failure::usage(message)));
    }
    let file = crate::shared::state::absolute(out).map_err(refuse)?;
    let key = Key::new().map_err(refuse)?;
    let audience = Audience::chosen(call.values.value("audience")).map_err(refuse)?;
    let sealed = sealed(
        call,
        scope,
        (&key, &audience),
        &parts(call).map_err(refuse)?,
        None,
    )?;
    match crate::shared::state::create_atomic(Path::new(&file), &sealed.bytes, 0o600) {
        Some(true) => {}
        Some(false) => {
            let message = format!("{file} is there already: name a new file");
            return Err(refuse(Failure::usage(message)));
        }
        None => return Err(refuse(Failure::internal(format!("cannot write {file}")))),
    }
    let shown = redact::home(&file, &crate::profile::context::home());
    let summary = format!("Sealed a share of session {id} in {shown}");
    let action = receipt(call, id, summary, &sealed, json!(shown));
    let mut data = sealed.data();
    data["file"] = json!(file);
    data["key"] = json!(key.text());
    let text = format!(
        "sealed session {id} in {file}: {}\n{}\nkey: {}\n{}.",
        sealed.counts(),
        sealed.notes(),
        key.text(),
        audience.reads("the file and the key")
    );
    Ok(recorded(
        call.json,
        data,
        &text,
        record_or_warn(call, action),
    ))
}
