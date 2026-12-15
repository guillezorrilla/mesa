//! `mesa usage reset codex` (ADR-0038): spends one Codex rate-limit reset credit after the person
//! confirms. Each attempt is written before the call and settled after (usage/reset_attempts.rs), so
//! a retry reports the first attempt's real outcome and never spends twice.

use std::io::IsTerminal;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};
use crate::usage::reset_attempts;

/// What each outcome means, for the person.
fn words(outcome: &str) -> &'static str {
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
    let resets = reset_attempts::file(call);
    let Some((id, retried)) = reset_attempts::open(&resets) else {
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
                reset_attempts::settle(&resets, &id, "failed");
                format!("No credit was spent: {reason}")
            };
            return Some(fail(json, "internal", &message));
        }
    };
    reset_attempts::settle(&resets, &id, outcome);
    if outcome == "reset" {
        crate::usage::provider_poll::poll(&crate::usage::provider_poll::file(call), "codex", true);
    }
    let data = json!({"agent": "codex", "outcome": outcome, "words": words(outcome), "attempt": id, "retried": retried});
    Some(say_data(json, &data, words(outcome)))
}
