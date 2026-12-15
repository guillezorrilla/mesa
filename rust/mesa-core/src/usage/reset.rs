//! `mesa usage reset codex` (ADR-0038): spends one Codex rate-limit reset credit after the person
//! confirms. Each attempt is written to the profile's `usage-resets.json` with a fresh id before
//! the call and settled after; an attempt Codex never answered is retried with its own id, Codex's
//! idempotency key, so a retry reports the first attempt's real outcome and never spends twice.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};
use crate::shared::state::Change;

fn file(call: &Call) -> PathBuf {
    Path::new(&crate::profile::context::path_of(call, "root")).join("usage-resets.json")
}

/// What each outcome means, for the person.
pub fn words(outcome: &str) -> &'static str {
    match outcome {
        "reset" => "Codex's limits are reset; one reset credit was spent.",
        "nothing-eligible" => {
            "Nothing to reset: no Codex limit a credit can refill is hit. No credit was spent."
        }
        "no-credit" => "No reset credit is left on this Codex account. Nothing was spent.",
        "already-applied" => "This reset was already applied; no second credit was spent.",
        _ => {
            "Codex answered with an outcome Mesa does not know; read the limits to see what changed."
        }
    }
}

/// The attempt to make: the unsettled one again, else a new one written now. Its id, and
/// whether it is a retry.
/// How long an unanswered attempt is retried with its key: an hour.
const RETRY_MS: i64 = 60 * 60 * 1000;

fn attempt(file: &Path) -> Option<(String, bool)> {
    crate::shared::state::change_json::<(String, bool), ()>(file, |current| {
        let mut all = current
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        // An unanswered attempt is retried with its key only while it is recent, so a new reset
        // days later is not read as the old one already applied.
        let recent = |a: &&Value| {
            let at = a["at"].as_str().and_then(crate::shared::schema::iso_ms);
            at.is_some_and(|at| crate::shared::state::now_ms() - at < RETRY_MS)
        };
        if let Some(open) = all
            .get("codex")
            .filter(|a| a.get("outcome").is_none())
            .filter(recent)
            && let Some(id) = open["id"].as_str()
        {
            return Change::Next(Value::Object(all.clone()), (id.to_owned(), true));
        }
        let Some(id) = crate::shared::state::uuid() else {
            return Change::Fail(());
        };
        let at = crate::shared::state::now_iso();
        all.insert("codex".into(), json!({"id": id, "at": at}));
        Change::Next(Value::Object(all), (id, false))
    })?
    .ok()
}

/// The attempt `id` settled with `outcome`.
fn settle(file: &Path, id: &str, outcome: &str) {
    let _ = crate::shared::state::change_json::<(), ()>(file, |current| {
        let mut all = current
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if let Some(a) = all.get_mut("codex").filter(|a| a["id"] == id) {
            a["outcome"] = json!(outcome);
            a["settledAt"] = json!(crate::shared::state::now_iso());
        }
        Change::Next(Value::Object(all), ())
    });
}

/// `mesa usage reset <agent> [--yes]`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    if call.arg("agent") != "codex" {
        return Some(fail(
            json,
            "usage",
            "only Codex has reset credits: mesa usage reset codex",
        ));
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    if !crate::usage::provider_poll::on(&config, "codex") {
        return Some(fail(
            json,
            "usage",
            "usage.polling.codex is off, so Mesa sends Codex no request",
        ));
    }
    if !call.values.given("yes") {
        // Only a terminal, and not --json, has a person to confirm.
        if json || !std::io::stdin().is_terminal() {
            return Some(fail(
                json,
                "usage",
                "confirm with mesa usage reset codex --yes",
            ));
        }
        let question = "Spend one Codex reset credit? It cannot be undone.";
        if !crate::decisions::guardrail_gate::confirm(question) {
            return Some(say_data(
                false,
                &json!({"outcome": "cancelled"}),
                "Not spent.",
            ));
        }
    }
    let resets = file(call);
    let Some((id, retried)) = attempt(&resets) else {
        return Some(fail(json, "internal", "cannot write the reset attempt"));
    };
    let outcome = match crate::usage::codex_account::consume(&id) {
        Ok(outcome) => outcome,
        Err((status, reason)) => {
            let message = if status == crate::usage::codex_account::NO_ANSWER {
                format!(
                    "{reason}. Run mesa usage reset codex again to learn what happened: it retries this attempt, so no second credit is spent."
                )
            } else {
                settle(&resets, &id, "failed");
                format!("No credit was spent: {reason}")
            };
            return Some(fail(json, "internal", &message));
        }
    };
    settle(&resets, &id, outcome);
    if outcome == "reset" {
        crate::usage::provider_poll::poll(&crate::usage::provider_poll::file(call), "codex", true);
    }
    let data = json!({"agent": "codex", "outcome": outcome, "words": words(outcome), "attempt": id, "retried": retried});
    Some(say_data(json, &data, words(outcome)))
}
