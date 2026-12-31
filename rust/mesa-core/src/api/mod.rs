//! API Studio keeps a profile's definitions separate from each live request.

pub(crate) mod automation;
mod browser_test;
mod checkout;
mod checks;
mod contract;
mod draft;
mod editor;
mod export;
pub(crate) use export::request_template;
mod example;
mod filter;
mod guidance;
mod hooks;
pub mod import;
pub mod investigate;
pub(crate) mod kept;
mod local;
mod model;
mod program;
pub mod protocol;
mod route;
mod runner;
mod schema;
mod sharing;
mod snippet;
mod store;
pub mod transport;

pub use editor::*;
pub use example::Example;
pub use hooks::*;
use kept::jar;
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
use crate::sessions::input::browser_open;

const MASK: &str = "[redacted]";

fn credential_text(text: &str) -> bool {
    text.trim_start()
        .get(..7)
        .is_some_and(|start| start.eq_ignore_ascii_case("Bearer "))
        || crate::decisions::guardrail::patterns::secret_in(text.as_bytes()).is_some()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendInput {
    request: Request,
    variables: Vec<Pair>,
    #[serde(default)]
    once: Vec<Pair>,
    #[serde(default)]
    authorization: Authorization,
    #[serde(default)]
    connection: transport::Connection,
    #[serde(default)]
    files: Vec<transport::Selection>,
    attempt: Option<String>,
    /// Read what a protocol client's peer offers instead of sending the request.
    #[serde(default)]
    describe: bool,
    /// The workspace whose kept cookies and certificates this send uses.
    #[serde(default)]
    jar: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cancel {
    cancel: String,
}

impl Request {
    fn prepare_send(&mut self, authorization: &Authorization) -> Result<(), Failure> {
        if self.requires_script || self.runner_hooks.blocked.is_some() {
            return Err(Failure::usage(
                "Unsupported scripts at /request. Nothing sent.",
            ));
        }
        if !self.runner_hooks.empty() {
            return Err(Failure::usage(
                "Use Run collection for imported request hooks. Nothing sent.",
            ));
        }
        self.authorize(authorization)
    }

    fn authorize(&mut self, authorization: &Authorization) -> Result<(), Failure> {
        match self.auth {
            None | Some(Auth::Curl(_)) => return Ok(()),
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
        let header = match header {
            AuthorizationRule::None => {
                if self.headers.iter().any(|row| {
                    row.enabled
                        && (row.key.contains("{{")
                            || store::authorization_header(&row.key, &row.description))
                }) {
                    return Err(Failure::usage(
                        "Remove authorization or dynamic header names before inheriting No auth.",
                    ));
                }
                self.auth = None;
                return Ok(());
            }
            AuthorizationRule::Curl(scheme) => {
                self.auth = Some(Auth::Curl(*scheme));
                return Ok(());
            }
            AuthorizationRule::Header(row) => row,
        };
        store::authorization_name(header).map_err(Failure::usage)?;
        if self.headers.iter().any(|row| {
            row.enabled
                && (row.key.eq_ignore_ascii_case(&header.key)
                    || store::authorization_header(&row.key, &row.description))
        }) {
            return Err(Failure::usage(
                "Remove conflicting authorization headers before inheriting.",
            ));
        }
        self.headers.push(header.clone());
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CheckInput {
    checks: Vec<Check>,
    response: Response,
    contract: Option<contract::Target>,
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
    let sealed = |name: &str| {
        Ok::<_, Failure>(kept::sealed::Store {
            file: file()?.with_file_name(name),
            profile: context::current(call),
        })
    };
    let jars = || sealed("api-jar.json");
    let secrets = || sealed("api-secrets.json");
    let (data, text) = match call.name.as_str() {
        "api handoff" => sharing::read(&input()?)?,
        "api share" => {
            if !call.json {
                return Err(Failure::usage("Use --json for local API sharing."));
            }
            (sharing::run(&file()?, &input()?)?, String::new())
        }
        "api filter" => filter::command(&input()?).map_err(Failure::usage)?,
        "api jar" => jar::command(&jars()?, &input()?)?,
        "api secrets" => kept::secrets::command(&secrets()?, &input()?)?,
        "api mock" => return local::mock(),
        "api capture" => return local::capture(),
        "api browser-test" => browser_test::command(&input()?)?,
        "api schema" => return protocol::schema(call, &input()?),
        "api protocol" => return protocol::run(call),
        "api automation" => {
            config::opened(call)?;
            automation::command(call, &input()?)?
        }
        "api list" => {
            let mut library = store::reopen(&file()?, &context::current(call))?;
            if call.values.given("secrets") {
                kept::secrets::fill(&secrets()?, &mut library);
            }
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
            let store = match call.values.given("secrets") {
                true => Some(secrets()?),
                false => None,
            };
            let saved = store::save(&file()?, library, &context::current(call), store.as_ref())?;
            (json!(saved), format!("Saved revision {}.", saved.revision))
        }
        "api draft" => {
            let checkout = match crate::git::command::selected_checkout(call, call.arg("project")) {
                Ok(value) => value,
                Err(code) => return Ok(code),
            };
            let preview = draft::prepare(
                call,
                checkout,
                read_stdin().as_deref(),
                &store::list(&file()?)?,
            )?;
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
            let bytes = crate::cli::piped::read_stdin_up_to(import::batch::INPUT_LIMIT + 1)
                .ok_or_else(|| Failure::usage("Pipe a ZIP archive or files on stdin."))?;
            let rows = import::batch::preview(&bytes).map_err(Failure::usage)?;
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
            #[derive(Deserialize)]
            #[serde(untagged, deny_unknown_fields)]
            enum Plan {
                Sources { sources: Vec<import::index::Source> },
                Choices(import::plan::Input),
            }
            let plan: Plan = serde_json::from_str(&input()?).map_err(|_| {
                Failure::usage("Pipe workspace and incoming inventories with optional all and choices on stdin.")
            })?;
            match plan {
                Plan::Sources { sources } => {
                    let groups = import::index::reconcile(sources).map_err(Failure::usage)?;
                    (
                        json!(groups),
                        format!("Reconciled {} files. Nothing saved.", groups.len()),
                    )
                }
                Plan::Choices(plan) => {
                    let rows = plan.plan().map_err(Failure::usage)?;
                    (
                        json!(rows),
                        format!("Planned {} items. Nothing saved.", rows.len()),
                    )
                }
            }
        }
        "api contract" => contract::run(call, &input()?)?,
        "api check" => {
            let CheckInput {
                checks,
                mut response,
                contract,
            } = serde_json::from_str(&input()?).map_err(|_| {
                Failure::usage("Pipe JSON containing checks, a captured response and an optional contract on stdin.")
            })?;
            model::valid_checks(&checks).map_err(Failure::usage)?;
            let contract::Promise {
                checks: promised,
                note,
            } = match (contract, call.flag("project")) {
                (None, _) => contract::Promise::default(),
                (Some(_), "") => {
                    return Err(Failure::usage(
                        "Choose the project that holds the contract with --project.",
                    ));
                }
                (Some(target), project) => {
                    let checkout = match crate::git::command::selected_checkout(call, project) {
                        Ok(checkout) => checkout,
                        Err(code) => return Ok(code),
                    };
                    let root = checkout["path"].as_str().unwrap_or_default();
                    contract::expect(root, &target, &response)?
                }
            };
            let suggestions = transport::recheck(&mut response, &checks, promised);
            let outcomes = response.outcomes;
            let passed = outcomes.iter().filter(|o| o.passed).count();
            let text = outcomes
                .iter()
                .filter(|o| !o.passed)
                .map(|o| {
                    format!(
                        "\nFailed: {}. Expected {}, got {}",
                        o.label, o.expected, o.actual
                    )
                })
                .collect::<String>();
            (
                json!({"outcomes": outcomes, "suggestions": suggestions, "note": note}),
                format!(
                    "{passed} of {} tests passed.{text}{}",
                    outcomes.len(),
                    note.map_or(String::new(), |note| format!("\n{note}"))
                ),
            )
        }
        "api run" | "api cancel" => return runner::answer(call),
        "api report" => {
            let text = runner::report::render(call.arg("format"), &input()?)?;
            (json!({"text": text}), text)
        }
        "api snippet" => {
            let mut input: snippet::Input = serde_json::from_str(&input()?).map_err(|_| {
                Failure::usage("Pipe request, variables and optional snippet language on stdin.")
            })?;
            if input.request.client.is_some() {
                return Err(Failure::usage("Snippets require an HTTP request."));
            }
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
            if send.request.client.is_some() || send.describe {
                return Err(Failure::usage("Use mesa api protocol for this request."));
            }
            send.request.prepare_send(&send.authorization)?;
            let kept = send
                .jar
                .clone()
                .map(|workspace| Ok::<_, Failure>((jars()?, workspace)))
                .transpose()?;
            if let Some((store, workspace)) = &kept {
                jar::fill(store, workspace, &mut send)?;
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
            // The answer is here already. A jar that cannot be written must not hide it.
            let unkept = kept
                .as_ref()
                .and_then(|(store, workspace)| jar::keep(store, workspace, &response).err());
            if let Some(reason) = response.exchange.as_ref().and_then(|x| x.interrupted) {
                return Err(
                    Failure::internal(transport::failure(&send.request, reason.into()))
                        .with(json!({"reason":"api_transport","partial":response})),
                );
            }
            let mut data = json!(response);
            let reason = guidance::reason(response.status);
            data["reasonPhrase"] = json!(reason);
            if response.status >= 500 && transport::may_write(&send.request) {
                data["writeUnconfirmed"] = json!(true);
            }
            if unkept.is_some() {
                data["cookiesNotKept"] = json!(true);
            }
            if let Some(hint) = guidance::hint(response.status, &response.body) {
                data["guidance"] = json!(hint);
            }
            (
                data,
                format!(
                    "HTTP {} {} in {} ms, {} bytes",
                    response.status, reason, response.elapsed_ms, response.bytes
                ),
            )
        }
        "api token" => {
            let ask: transport::token::Ask = serde_json::from_str(&input()?).map_err(|_| {
                Failure::usage("Pipe JSON with grant (authorizationCode, clientCredentials, password or refreshToken), tokenUrl and clientId on stdin.")
            })?;
            crate::profile::managed::current()
                .map_err(|_| Failure::usage("Check the managed configuration."))?;
            let running = ask
                .attempt
                .as_deref()
                .map(|id| Named::begin(call, Scope::Exchange, id))
                .transpose()?;
            let stopped = || running.as_ref().is_some_and(Named::cancelled);
            let token = ask
                .token(&stopped, |url| match browser_open::open_external(url) {
                    Some(Ok(_)) => Ok(()),
                    _ => Err("Could not open the browser.".into()),
                })
                .map_err(Failure::usage)?;
            (token, "Got an access token. Use --json to read it.".into())
        }
        "api investigate" | "api proposal" => {
            let code = match call.flag("project") {
                "" => None,
                project => {
                    let checkout = match crate::git::command::selected_checkout(call, project) {
                        Ok(checkout) => checkout,
                        Err(code) => return Ok(code),
                    };
                    let root = checkout["path"].as_str().unwrap_or_default();
                    Some(investigate::Code::at(project, root)?)
                }
            };
            if call.name == "api investigate" {
                let ask = serde_json::from_str(&input()?).map_err(|_| {
                    Failure::usage("Pipe JSON with a kind (ask, investigate, tests or fix) and optional question, request, response and error on stdin.")
                })?;
                let asked = investigate::ask(&ask, code.as_ref())?;
                let text = asked["prompt"].as_str().map_or_else(
                    || {
                        let rows = asked["attachments"].as_array().into_iter().flatten();
                        rows.filter_map(|row| row["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n\n")
                    },
                    str::to_owned,
                );
                (asked, text)
            } else {
                let reply = serde_json::from_str(&input()?).map_err(|_| {
                    Failure::usage("Pipe JSON with the reply and its optional request on stdin.")
                })?;
                let asked = call.flag("revision");
                let stale = !asked.is_empty() && code.is_some_and(|code| code.moved(asked));
                let proposal = investigate::proposal(&reply, stale).map_err(Failure::usage)?;
                let text = proposal["task"]
                    .as_str()
                    .or(proposal["kind"].as_str())
                    .unwrap_or_default()
                    .to_owned();
                (proposal, text)
            }
        }
        _ => return Err(Failure::usage("Unknown API command.")),
    };
    Ok(say_data(call.json, &data, &text))
}
