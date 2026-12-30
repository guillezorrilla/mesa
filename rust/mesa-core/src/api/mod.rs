//! API Studio keeps a profile's definitions separate from each live request.

mod checks;
mod draft;
mod editor;
mod export;
pub mod import;
mod model;
mod snippet;
mod store;
pub mod transport;

pub use editor::*;
pub use model::*;
use store::sensitive;

use std::path::PathBuf;
use std::process::ExitCode;

use crate::agents::ask::{self, Named, Scope};
use serde::Deserialize;
use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::cli::piped::read_stdin;
use crate::profile::{config, context};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendInput {
    request: Request,
    variables: Vec<Pair>,
    #[serde(default)]
    once: Vec<Pair>,
    #[serde(default)]
    authorization: std::collections::BTreeMap<String, Pair>,
    #[serde(default)]
    connection: transport::Connection,
    attempt: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cancel {
    cancel: String,
}

impl Request {
    fn authorize(
        &mut self,
        authorization: &std::collections::BTreeMap<String, Pair>,
    ) -> Result<(), Failure> {
        match self.auth {
            None => return Ok(()),
            Some(Auth::Blocked) => {
                return Err(Failure::usage(
                    "Choose authorization before sending this imported request.",
                ));
            }
            Some(Auth::Inherit) => {}
        }
        let mut folder = self.folder.as_str();
        let header = loop {
            if let Some(row) = authorization.get(folder) {
                break row;
            }
            if folder.is_empty() {
                return Err(Failure::usage(
                    "Set folder or collection authorization first.",
                ));
            }
            folder = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
        };
        store::authorization_name(header).map_err(Failure::usage)?;
        if self.headers.iter().any(|row| {
            row.enabled
                && (row.key.eq_ignore_ascii_case(&header.key)
                    || row.key.eq_ignore_ascii_case("authorization")
                    || row.description == "API key authorization"
                    || row.key.eq_ignore_ascii_case("x-api-key"))
        }) {
            return Err(Failure::usage(
                "Remove conflicting authorization headers before inheriting.",
            ));
        }
        self.headers.push(header.clone());
        Ok(())
    }
}

fn input() -> Result<String, Failure> {
    read_stdin()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| Failure::usage("Pipe UTF-8 input on stdin."))
}

pub(crate) fn answer(call: &Call) -> ExitCode {
    run(call).unwrap_or_else(|error| error.answer(call.json))
}

fn run(call: &Call) -> Result<ExitCode, Failure> {
    let file = || {
        config::opened(call)?;
        Ok::<_, Failure>(PathBuf::from(context::path_of(call, "root")).join("api.json"))
    };
    let (data, text) = match call.name.as_str() {
        "api list" => {
            let library = store::list(&file()?)?;
            let names = library
                .workspaces
                .iter()
                .map(|w| w.name.as_str())
                .collect::<Vec<_>>();
            (json!(library), names.join("\n"))
        }
        "api save" => {
            let library = serde_json::from_str(&input()?).map_err(|_| {
                Failure::usage("Pipe the API library JSON with its revision on stdin.")
            })?;
            let saved = store::save(&file()?, library)?;
            (json!(saved), format!("Saved revision {}.", saved.revision))
        }
        "api draft" => {
            let checkout = match crate::git::command::selected_checkout(call, call.arg("project")) {
                Ok(value) => value,
                Err(code) => return Ok(code),
            };
            let preview =
                draft::prepare(checkout, read_stdin().as_deref(), &store::list(&file()?)?)?;
            let text = format!(
                "{} unsent requests. Nothing saved.",
                preview["collection"]["requests"]
                    .as_array()
                    .map_or(0, Vec::len)
            );
            (preview, text)
        }
        "api import" => {
            let preview = import::parse(&input()?).map_err(Failure::usage)?;
            (
                json!(preview),
                format!(
                    "Preview of {} collections and {} environments. Nothing saved.",
                    preview.collections.len(),
                    preview.environments.len()
                ),
            )
        }
        "api archive" => {
            let bytes = crate::cli::piped::read_stdin_up_to(import::archive::INPUT_LIMIT + 1)
                .ok_or_else(|| Failure::usage("Pipe a ZIP archive on stdin."))?;
            let rows = import::archive::preview(&bytes).map_err(Failure::usage)?;
            let good = rows.iter().filter(|row| row.get("data").is_some()).count();
            let text = format!(
                "{good} definitions, {} failed. Nothing saved.",
                rows.len() - good
            );
            (json!(rows), text)
        }
        "api export" => {
            let collection = serde_json::from_str(&input()?)
                .map_err(|_| Failure::usage("Pipe one API Studio collection as JSON."))?;
            let document = export::postman(&collection).map_err(Failure::usage)?;
            let text = document.to_string();
            (document, text)
        }
        "api plan" => {
            let plan: import::plan::Input = serde_json::from_str(&input()?).map_err(|_| {
                Failure::usage("Pipe workspace and incoming inventories with optional all and choices on stdin.")
            })?;
            let rows = plan.plan().map_err(Failure::usage)?;
            (
                json!(rows),
                format!("Planned {} items. Nothing saved.", rows.len()),
            )
        }
        "api snippet" => {
            let mut input: snippet::Input = serde_json::from_str(&input()?).map_err(|_| {
                Failure::usage("Pipe request, variables and optional snippet language on stdin.")
            })?;
            input.request.authorize(&input.authorization)?;
            let export = snippet::render(input).map_err(Failure::usage)?;
            (json!(export), export.snippet)
        }
        "api send" => {
            let raw = input()?;
            if let Ok(cancel) = serde_json::from_str::<Cancel>(&raw) {
                let cancelled = ask::cancel(call, Scope::Exchange, &cancel.cancel)?;
                return Ok(say_data(
                    call.json,
                    &json!({"cancelled":cancelled}),
                    if cancelled {
                        "Cancellation requested."
                    } else {
                        "No active request."
                    },
                ));
            }
            let mut send: SendInput = serde_json::from_str(&raw).map_err(|_| {
                Failure::usage("Pipe JSON containing request and variables on stdin.")
            })?;
            send.request.authorize(&send.authorization)?;
            if send
                .request
                .body_draft
                .as_ref()
                .is_some_and(BodyDraft::requires_files)
            {
                return Err(Failure::usage(
                    "File and multipart drafts are for export only.",
                ));
            }
            let running = send
                .attempt
                .as_deref()
                .map(|id| Named::begin(call, Scope::Exchange, id))
                .transpose()?;
            let response =
                transport::send(&send, &|| running.as_ref().is_some_and(Named::cancelled))
                    .map_err(|reason| {
                        if reason == transport::CONFIRM_ORIGIN && send.connection.origin.is_none() {
                            Failure::usage(reason).with(json!({"reason":"confirm_origin"}))
                        } else {
                            Failure::internal(reason).with(json!({"reason":"api_transport"}))
                        }
                    })?;
            (
                json!(response),
                format!(
                    "HTTP {} in {} ms, {} bytes",
                    response.status, response.elapsed_ms, response.bytes
                ),
            )
        }
        _ => return Err(Failure::usage("Unknown API command.")),
    };
    Ok(say_data(call.json, &data, &text))
}
