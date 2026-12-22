//! `mesa audit`: export, status and key.

use std::io::IsTerminal;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::audit::{export, sink, status, verify};
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};

pub fn answer(call: &Call) -> Result<ExitCode, Failure> {
    // Whoever checks what was collected may have no profile.
    if call.name == "audit verify" {
        let data = verify::run(call.arg("folder"))?;
        let code = say_data(call.json, &data, &verify::described(&data));
        return Ok(match data["intact"] == true {
            true => code,
            false => ExitCode::FAILURE,
        });
    }
    let config = crate::profile::config::opened(call)?;
    let (data, text) = match call.name.as_str() {
        "audit export" => {
            let to = call.values.value("to").unwrap_or_default();
            if to.is_empty() {
                return Err(Failure::usage("--to must be a folder"));
            }
            let data = export::run(call, &config, to)?;
            let text = format!("{} lines written to {to}", data["written"]);
            (data, text)
        }
        "audit key" => {
            crate::profile::context::person_only("Giving the audit log's token")?;
            let name = sink::keep_key(call, given)?;
            let text = format!("{name} is in the Keychain; the next hourly sending uses it");
            (json!({"kept": name}), text)
        }
        _ => {
            let data = status::status(call, &config)?;
            let text = described(&data);
            (data, text)
        }
    };
    Ok(say_data(call.json, &data, &text))
}

/// The token, typed at a hidden prompt or piped in. A refusal never repeats it.
fn given() -> Result<String, Failure> {
    let given = if std::io::stdin().is_terminal() {
        crate::cli::ask_secret::ask("Token: ").unwrap_or_default()
    } else {
        let piped = crate::cli::piped::read_stdin().unwrap_or_default();
        String::from_utf8_lossy(&piped).into_owned()
    };
    let token = given.trim();
    let fits =
        !token.is_empty() && token.len() <= 4096 && token.bytes().all(|b| b.is_ascii_graphic());
    match fits {
        true => Ok(token.to_owned()),
        false => Err(Failure::usage(
            "give the token alone: type it at the prompt or pipe it in",
        )),
    }
}

fn described(status: &Value) -> String {
    if status["managed"] != true {
        return "no company collects this Mac's records; mesa audit export writes them to a folder"
            .into();
    }
    let Some(to) = status["sink"]["to"].as_str() else {
        let why = status["lastError"]
            .as_str()
            .unwrap_or("this version does not send there");
        return format!("nothing is sent: {why}");
    };
    let mut lines = vec![format!("records go to {to}")];
    if status["profileHere"] == false {
        let names: Vec<&str> = status["profiles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        lines.push(format!(
            "only from the profile {}, which this Mac does not have: nothing is sent",
            names.join(", ")
        ));
    } else if status["sends"] == false {
        lines.push("not from this profile".into());
    } else {
        let sent = status["lastSent"].as_str().unwrap_or("never");
        lines.push(format!("last sent: {sent}; waiting: {}", status["pending"]));
        lines.extend(status["lastError"].as_str().map(|why| format!("! {why}")));
        if status["scheduler"] == json!(false) {
            lines.push(
                "! nothing is sent until the scheduler is on: mesa automations install".into(),
            );
        }
    }
    lines.join("\n")
}
