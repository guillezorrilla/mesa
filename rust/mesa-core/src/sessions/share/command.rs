//! `mesa share`: which command answers, a session sealed into a file, and a sealed share read again.

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use super::audience::Audience;
use super::opening::received;
use super::seal::sealing::{parts, receipt, sealed, switched_on};
use super::seal::{Key, bundle};
use super::{manage, publish};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::receipts::write::{record_or_warn, recorded};
use crate::shared::text::redact;

pub fn answer(call: &Call) -> ExitCode {
    let done = match call.name.as_str() {
        "share read" => read(call),
        "share show" => super::opening::start::show(call),
        "share list" => manage::list(call),
        "share link" => manage::link(call),
        "share update" => publish::update(call),
        "share remove" => manage::remove(call),
        name if name.starts_with("share store ") => {
            super::bucket::own::answer(call).map_err(|failure| failure.answer(call.json))
        }
        _ => share(call),
    };
    done.unwrap_or_else(|code| code)
}

fn share(call: &Call) -> Result<ExitCode, ExitCode> {
    let refuse = |failure: Failure| failure.answer(call.json);
    crate::profile::context::person_only("mesa share").map_err(refuse)?;
    let id = call.arg("session");
    let pinned = switched_on(call, id).map_err(refuse)?;
    let Some(out) = call.values.value("out") else {
        return publish::share(call, pinned.as_deref());
    };
    if call.values.given("expires") || call.values.given("store") {
        let message = "--expires and --store are for a share by link, not a file";
        return Err(refuse(Failure::usage(message)));
    }
    let file = crate::shared::state::absolute(out).map_err(refuse)?;
    let key = Key::new().map_err(refuse)?;
    let audience = Audience::chosen(call.values.value("audience")).map_err(refuse)?;
    let sealed = sealed(
        call,
        id,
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

/// `mesa share read`: a share opened, from a sealed file or by its link.
fn read(call: &Call) -> Result<ExitCode, ExitCode> {
    let bundle = super::opening::open::opened(call).map_err(|failure| failure.answer(call.json))?;
    if call.values.given("summary") {
        let mut said = received::summary(&bundle);
        let here = super::opening::reader::summary(call, &bundle);
        let here = here.map_err(|failure| failure.answer(call.json))?;
        for (key, value) in here.as_object().into_iter().flatten() {
            said[key] = value.clone();
        }
        let text = |k: &str| said[k].as_str().unwrap_or("unknown").to_owned();
        let files = bundle::files(&bundle);
        let line = format!(
            "{}\n{}, {}: {} turns, {files} files\n{}",
            text("title"),
            text("project"),
            text("agent"),
            said["turns"],
            match said["matches"][0].as_str() {
                Some(own) => format!(
                    "Its project here is {}",
                    crate::sessions::record::store::project_label(own)
                ),
                None => "This Mac does not have its project".to_owned(),
            }
        );
        return Ok(say_data(call.json, &said, &line));
    }
    let text = super::opening::markdown::of(&bundle);
    Ok(say_data(call.json, &bundle, text.trim_end()))
}
