//! `mesa decisions key set` (decisions/models.ts `keys.set` over systemone.ts `systemOneBackend`):
//! the key, typed at a hidden prompt or piped in, tested with one call that asks an invented
//! question, then kept in the Keychain; its model is chosen when no other is with a key. A
//! Cloudflare token needs the account ID, kept in config.yaml. A failed test saves nothing.

use std::io::IsTerminal;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::shared::keychain::failed;

/// TEST_STATE and TEST_QUESTIONS: the one question a key's test asks.
const TEST_STATE: &str =
    "A coding agent finished its turn: the tests pass and it waits for the next instruction.";

/// ON_DEMAND_MS: a call a person waits on.
const DEADLINE_S: u64 = 10;

/// `systemOneBackend(...).answer(TEST_STATE, TEST_QUESTIONS)`: `Ok` when the model answers.
fn test(model: &str, key: &str, account: Option<&str>) -> Option<Result<(), Failure>> {
    let question = json!({
        "kind": "Choice",
        "id": "state",
        "options": ["working", "idle"],
        "instructions": "Which state is this coding agent session in?",
    });
    let asked =
        crate::decisions::systemone::ask(model, key, account, TEST_STATE, &[question], DEADLINE_S)?;
    Some(asked.map(|_| ()))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let provider = call.arg("provider");
    let label = match provider {
        "typesafe" => "TypeSafe key",
        "cloudflare" => "Cloudflare API token",
        _ => "key",
    };
    let value = if std::io::stdin().is_terminal() {
        crate::cli::ask_secret::ask(&format!("{label}: "))?
    } else {
        String::from_utf8_lossy(&crate::cli::piped::read_stdin()?).into_owned()
    };
    let model = match provider {
        "typesafe" => "jev",
        "cloudflare" => "clef",
        _ => {
            let message = format!("unknown key {provider}; one of typesafe, cloudflare");
            return Some(usage_error(json, &message));
        }
    };
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let before = &config["decisions"];
    let key = crate::shared::formats::schema::js_trim(&value);
    if key.is_empty() {
        return Some(usage_error(
            json,
            "no key given: type it at the prompt or pipe it in",
        ));
    }
    let account = call
        .values
        .value("account")
        .map(crate::shared::formats::schema::js_trim)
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
    let profile = crate::profile::context::current(call);
    let added_at = crate::shared::state::iso(crate::shared::state::now_ms());
    let stored = json!({"key": key, "addedAt": added_at});
    let service = crate::profile::keyed::keys_service(&profile);
    // Everything that could hand the call to the original is settled before the Keychain write:
    // the saved key's row and the config writes (the model's with the only value it can take).
    // Reads after it are core's own, in its order, and answer whatever the items hold.
    let (row, cells) =
        crate::profile::keyed::key_row(provider, Some((json!(key), Some(json!(added_at)))))?;
    // ConfigSchema defaults decisions.model, so a loaded config has one.
    let active = before["model"].as_str().unwrap_or_default();
    let account = account.filter(|a| Some(*a) != kept);
    if let Err(message) = crate::shared::keychain::set(
        &service,
        provider,
        &crate::shared::formats::js_json::compact(&stored),
    )? {
        return Some(failed(json, &message));
    }
    if let Some(a) = account
        && let Err(code) =
            crate::profile::config_set::set_value(call, "decisions.cloudflareAccount", json!(a))
    {
        return Some(code);
    }
    let other_set =
        match crate::profile::keyed::has_key(&profile, crate::profile::keyed::other(model))? {
            Err(message) => return Some(failed(json, &message)),
            Ok(set) => set,
        };
    let next = if active == model || other_set {
        active
    } else {
        model
    };
    if next != active
        && let Err(code) =
            crate::profile::config_set::set_value(call, "decisions.model", json!(next))
    {
        return Some(code);
    }
    // `row(provider)`: keys.list reads both items, and the first failure answers; the saved
    // key's row is the one shown.
    if let Err(message) = crate::profile::keyed::read_both(&profile)? {
        return Some(failed(json, &message));
    }
    let refs: Vec<&str> = cells.iter().map(String::as_str).collect();
    let mut lines = crate::cli::columns::columns(&[refs]);
    lines.push(format!("model {next}"));
    let data = json!({"key": row, "model": next});
    Some(say_data(json, &data, &lines.join("\n")))
}
