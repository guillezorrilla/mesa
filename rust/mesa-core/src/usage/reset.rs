//! `mesa usage reset codex` (ADR-0038): spends one Codex rate-limit reset credit after the person
//! confirms. Each attempt is written before the call and settled once its outcome is known
//! (usage/reset_attempts.rs), so a retry reports the first attempt's real outcome and never spends
//! twice. That nothing was spent is said only when it is certain.

use std::io::IsTerminal;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data};
use crate::usage::reset_attempts;

/// What each outcome means, for the person. On a retry, the try before it may have spent the
/// credit, so its words do not say none was.
fn words(outcome: &str, retried: bool) -> &'static str {
    match (outcome, retried) {
        ("reset", _) => "Codex's limits are reset; one reset credit was spent.",
        ("nothing-eligible", false) => {
            "Nothing to reset: no Codex limit a credit can refill is hit. No credit was spent."
        }
        ("nothing-eligible", true) => {
            "Nothing to reset: no Codex limit a credit can refill is hit now."
        }
        ("no-credit", false) => "No reset credit is left on this Codex account. Nothing was spent.",
        ("no-credit", true) => "No reset credit is left on this Codex account.",
        ("already-applied", _) => "This reset was already applied; no second credit was spent.",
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
    if !crate::usage::polling::provider_poll::on(&config, "codex") {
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
        if !crate::decisions::guardrail::gate::confirm(question) {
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
    let outcome = match crate::usage::polling::codex_account::consume(&id) {
        Ok(outcome) => outcome,
        Err(no_result) => {
            let (_, reason) = no_result.why;
            let unspent = !no_result.may_have_acted && reset_attempts::settle_unspent(&resets, &id);
            let message = if unspent {
                format!("No credit was spent: {reason}")
            } else {
                format!(
                    "{reason}. Whether a credit was spent is unknown. Run mesa usage reset codex (or Use reset) again to learn it: it retries this attempt, so no second credit is spent."
                )
            };
            return Some(fail(json, "internal", &message));
        }
    };
    reset_attempts::settle(&resets, &id, outcome);
    // Every outcome says the numbers Mesa has are old: the polled ones go, so a read that fails
    // leaves no reset to offer on them.
    let polled = crate::usage::polling::provider_poll::file(call);
    crate::usage::polling::provider_poll::forget(&polled, "codex");
    crate::usage::polling::provider_poll::poll(&polled, "codex", true);
    let words = words(outcome, retried);
    let data = json!({"agent": "codex", "outcome": outcome, "words": words, "attempt": id, "retried": retried});
    Some(say_data(json, &data, words))
}
