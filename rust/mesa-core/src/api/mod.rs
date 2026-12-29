//! API Studio keeps a profile's definitions separate from each live request.

mod checks;
pub mod import;
mod model;
mod snippet;
mod store;
pub mod transport;

pub use model::*;
use store::sensitive;

use std::path::PathBuf;
use std::process::ExitCode;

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
        "api send" | "api snippet" => {
            let send: SendInput = serde_json::from_str(&input()?).map_err(|_| {
                Failure::usage("Pipe JSON containing request and variables on stdin.")
            })?;
            if call.name == "api snippet" {
                let snippet =
                    snippet::curl(&send.request, &send.variables).map_err(Failure::usage)?;
                return Ok(say_data(call.json, &json!({"snippet":snippet}), &snippet));
            }
            let response =
                transport::send(&send.request, &send.variables).map_err(Failure::internal)?;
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
