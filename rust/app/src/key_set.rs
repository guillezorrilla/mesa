//! `mesa decisions key set` (decisions/models.ts `keys.set` over systemone.ts `systemOneBackend`):
//! the key, typed at a hidden prompt or piped in, tested with one call that asks an invented
//! question, then kept in the Keychain; its model is chosen when no other is with a key. A
//! Cloudflare token needs the account ID, kept in config.yaml. A failed test saves nothing.

use std::io::IsTerminal;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::http::{TIMED_OUT, encode_uri_component, request_within};
use crate::keychain::failed;
use crate::output::{Failure, say_data, usage_error};

/// TEST_STATE and TEST_QUESTIONS: the one question a key's test asks.
const TEST_STATE: &str =
    "A coding agent finished its turn: the tests pass and it waits for the next instruction.";

/// ON_DEMAND_MS: a call a person waits on.
const DEADLINE_S: u64 = 10;

/// `statusError`: why a status failed, naming the provider and never the key.
fn status_error(label: &str, status: u16) -> Failure {
    let internal = |why: String| Failure::internal(format!("{label} {why}"));
    match status {
        401 | 403 => Failure::new(
            "invalid_config",
            format!("{label} rejected the key (HTTP {status})"),
        ),
        422 => internal("refused the request (HTTP 422)".into()),
        429 => internal("rate limit reached (HTTP 429)".into()),
        529 => internal("is overloaded (HTTP 529)".into()),
        500.. => internal(format!("is unavailable (HTTP {status})")),
        _ => internal(format!("answered HTTP {status}")),
    }
}

/// `CloudflareEnvelope`.
fn envelope_ok(b: &Value) -> bool {
    b.is_object()
        && b["success"].is_boolean()
        && b.get("errors").is_none_or(|e| {
            e.as_array().is_some_and(|a| {
                a.iter().all(|x| {
                    x.is_object()
                        && x.get("code").is_none_or(Value::is_number)
                        && x["message"].is_string()
                })
            })
        })
}

/// `WireAnswer`.
fn wire_ok(w: &Value) -> bool {
    let num = |k: &str| w[k].is_number();
    let probabilities = || {
        w["probabilities"]
            .as_object()
            .is_some_and(|m| m.values().all(Value::is_number))
    };
    w.is_object()
        && match w["type"].as_str() {
            Some("noul") => num("noul"),
            Some("choice") => w["choice"].is_string() && probabilities() && num("confidence"),
            Some("score") => num("score") && probabilities() && num("confidence"),
            _ => false,
        }
}

/// `toFaro` for the test's Choice: whether the wire answer answers it.
fn answers(wire: &Value) -> bool {
    let names = ["working", "idle"];
    let Some(choice) = wire["choice"].as_str().filter(|_| wire["type"] == "choice") else {
        return false;
    };
    if !names.contains(&choice) {
        return false;
    }
    let ps: Vec<Option<f64>> = names
        .iter()
        .map(|n| wire["probabilities"][n].as_f64())
        .collect();
    if ps.iter().any(|p| p.is_none_or(|p| p < 0.0)) {
        return false;
    }
    let total: f64 = ps.iter().map(|p| p.unwrap_or(0.0)).sum();
    if !(total > 0.99 && total < 1.01) {
        return false;
    }
    let scaled: Vec<f64> = ps.iter().map(|p| p.unwrap_or(0.0) / total).collect();
    let top = scaled.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let picked = names
        .iter()
        .position(|n| *n == choice)
        .map_or(0.0, |i| scaled[i]);
    picked >= top - 1e-3
}

/// `systemOneBackend(...).answer(TEST_STATE, TEST_QUESTIONS)`: `Ok` when the model answers.
fn test(model: &str, key: &str, account: Option<&str>) -> Option<Result<(), Failure>> {
    let clef = model == "clef";
    let label = if clef { "CLEF" } else { "Jev" };
    let (url, id) = if clef {
        let account = encode_uri_component(account.unwrap_or_default());
        let url = format!(
            "https://api.cloudflare.com/client/v4/accounts/{account}/ai/run/@cf/cloudflare/clef"
        );
        (url, "clef")
    } else {
        (
            "https://api.typesafe.ai/v1/systemone".to_owned(),
            "jev-1.13.0",
        )
    };
    let question = json!({
        "type": "choice",
        "instructions": "Which state is this coding agent session in?",
        "criteria": {"working": null, "idle": null},
    });
    let body = json!({"state": TEST_STATE, "model": id, "questions": {"state": question}});
    // fetch's Headers: a value past Latin-1, or with a NUL, CR or LF, is a TypeError before any request.
    if key
        .chars()
        .any(|c| c as u32 > 0xff || matches!(c, '\0' | '\r' | '\n'))
    {
        return Some(Err(Failure::internal(format!(
            "{label} could not be reached"
        ))));
    }
    // shortcut: fetch sends a Latin-1 key's characters as single bytes and curl's config sends UTF-8,
    // so such a key (which the Keychain refuses anyway) goes to the original.
    if !key.is_ascii() {
        return None;
    }
    let bearer = format!("Bearer {key}");
    let headers = [
        ("content-type", "application/json"),
        ("authorization", bearer.as_str()),
    ];
    let body = crate::js_json::compact(&body);
    let response = match request_within("POST", &url, &headers, Some(&body), Some(DEADLINE_S))? {
        Err(why) if why == TIMED_OUT => {
            let message = format!("{label} did not answer within {}000 ms", DEADLINE_S);
            return Some(Err(Failure::new("timeout", message)));
        }
        Err(_) => {
            return Some(Err(Failure::internal(format!(
                "{label} could not be reached"
            ))));
        }
        Ok(r) => r,
    };
    if !response.ok() {
        if clef && let Some(b) = response.json()?.filter(envelope_ok) {
            let why = match b["errors"][0]["code"].as_f64() {
                Some(3036.0) => Some(
                    "daily free allocation is used up (HTTP 429): it resets at 00:00 UTC, or move to Workers Paid",
                ),
                Some(3040.0) => Some("is out of capacity (HTTP 429)"),
                _ => None,
            };
            if let Some(why) = why {
                return Some(Err(Failure::internal(format!("{label} {why}"))));
            }
        }
        return Some(Err(status_error(label, response.status)));
    }
    let mut reply = response.json()?.unwrap_or(Value::Null);
    if clef {
        if !envelope_ok(&reply) {
            return Some(Err(Failure::internal("CLEF answered an unexpected body")));
        }
        if reply["success"] != true {
            let why = reply["errors"][0]["message"]
                .as_str()
                .unwrap_or("no reason given");
            return Some(Err(Failure::internal(format!(
                "CLEF reported an error: {why}"
            ))));
        }
        reply = reply["result"].take();
    }
    let well = reply.is_object()
        && reply["model"].is_string()
        && reply["answers"]
            .as_object()
            .is_some_and(|m| m.values().all(wire_ok))
        && reply
            .get("usage")
            .is_none_or(|u| u.is_object() && u["input_tokens"].is_number());
    if !well {
        return Some(Err(Failure::internal(format!(
            "{label} answered an unexpected body"
        ))));
    }
    if !answers(&reply["answers"]["state"]) {
        return Some(Err(Failure::internal(format!(
            "{label} did not answer state"
        ))));
    }
    Some(Ok(()))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let provider = call.one("provider")?;
    let label = match provider {
        "typesafe" => "TypeSafe key",
        "cloudflare" => "Cloudflare API token",
        _ => "key",
    };
    let value = if std::io::stdin().is_terminal() {
        crate::ask_secret::ask(&format!("{label}: "))?
    } else {
        String::from_utf8_lossy(&crate::piped::read_stdin()?).into_owned()
    };
    let model = match provider {
        "typesafe" => "jev",
        "cloudflare" => "clef",
        _ => {
            let message = format!("unknown key {provider}; one of typesafe, cloudflare");
            return Some(usage_error(json, &message));
        }
    };
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let before = &config["decisions"];
    let key = crate::schema::js_trim(&value);
    if key.is_empty() {
        return Some(usage_error(
            json,
            "no key given: type it at the prompt or pipe it in",
        ));
    }
    let account = call
        .values
        .value("account")
        .map(crate::schema::js_trim)
        .filter(|a| !a.is_empty());
    if account.is_some() && provider != "cloudflare" {
        return Some(usage_error(
            json,
            "--account goes with a cloudflare token only",
        ));
    }
    let kept = before["cloudflareAccount"].as_str();
    let account_id = account.or(kept).filter(|a| !a.is_empty());
    if provider == "cloudflare" && account_id.is_none() {
        let message = "a Cloudflare token needs its account ID: --account <id>";
        return Some(usage_error(json, message));
    }
    if let Err(f) = test(model, key, account_id)? {
        let message = format!("{}; the key was not saved", f.message);
        return Some(Failure::new(f.code, message).answer(json));
    }
    let profile = crate::profile::name(call)?;
    let added_at = crate::state::iso(crate::state::now_ms());
    let stored = json!({"key": key, "addedAt": added_at});
    let service = crate::keyed::keys_service(&profile);
    // Everything that could hand the call to the original is settled before the Keychain write:
    // the other item (hasKey reads it before the list does), the rows and the config writes.
    let other_key = crate::keyed::key_of(crate::keyed::other(model));
    let other_raw = crate::keychain::get(&service, other_key)?.ok()?;
    let other_set = other_raw.as_deref().is_some_and(|r| !r.is_empty());
    crate::keyed::key_row(provider, Some((key.to_owned(), Some(added_at))))?;
    crate::keyed::key_row(
        other_key,
        crate::keyed::stored_of(other_raw.unwrap_or_default())?,
    )?;
    let active = before["model"].as_str()?;
    let next = if active == model || other_set {
        active
    } else {
        model
    };
    let account = account.filter(|a| Some(*a) != kept);
    if let Some(a) = account {
        crate::config_set::settles(call, "decisions.cloudflareAccount", json!(a))?;
    }
    if next != active {
        crate::config_set::settles(call, "decisions.model", json!(next))?;
    }
    if let Err(message) =
        crate::keychain::set(&service, provider, &crate::js_json::compact(&stored))?
    {
        return Some(failed(json, &message));
    }
    if let Some(a) = account
        && let Err(code) =
            crate::config_set::set_value(call, "decisions.cloudflareAccount", json!(a))?
    {
        return Some(code);
    }
    if next != active
        && let Err(code) = crate::config_set::set_value(call, "decisions.model", json!(next))?
    {
        return Some(code);
    }
    let (rows, cells) = match crate::keyed::key_rows(&profile)? {
        Err(message) => return Some(failed(json, &message)),
        Ok(rows) => rows,
    };
    let at = rows.iter().position(|r| r["provider"] == provider)?;
    let refs: Vec<&str> = cells[at].iter().map(String::as_str).collect();
    let mut lines = crate::columns::columns(&[refs]);
    lines.push(format!("model {next}"));
    let data = json!({"key": rows[at], "model": next});
    Some(say_data(json, &data, &lines.join("\n")))
}
