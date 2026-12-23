//! The guardrail (decisions/guardrail.ts `checkGuardrail` through faro.ts): its verdict on a text,
//! from decisions/guardrail/patterns.rs's secrets and destructive commands, the profile's keys and the
//! project's level; `mesa guardrail check` prints it, recorded nowhere.

pub mod gate;
pub mod patterns;

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;

/// `secrets` in context.ts: each key's stored value and what its `env:` reference resolves to
/// (`resolveKey`); none without a config.
/// Always `Some`: callers still take an Option.
pub(crate) fn secrets(config: Option<&Value>) -> Option<Vec<String>> {
    let keys = config.and_then(|c| c["keys"].as_object());
    let mut out = Vec::new();
    // ConfigSchema's keys are strings; anything else holds no secret.
    for value in keys
        .into_iter()
        .flat_map(|k| k.values())
        .filter_map(Value::as_str)
    {
        out.push(value.to_owned());
        match value.strip_prefix("env:") {
            // A name no environment can hold resolves to nothing, as `env[name]` does.
            Some(name) if name.is_empty() || name.contains(['=', '\0']) => {}
            Some(name) => {
                if let Some(resolved) = std::env::var_os(name) {
                    out.push(resolved.to_string_lossy().into_owned());
                }
            }
            None => out.push(value.to_owned()),
        }
    }
    Some(out)
}

/// faro.ts's `level`: the project's `guardrail` from its mesa.yaml through the registry, none
/// when the registry, the entry or the file does not read (its catch).
fn level(call: &Call, project: &str) -> Option<String> {
    let project = crate::projects::registry::project_named(call, project)?;
    Some(project["guardrail"].as_str()?.to_owned())
}

/// `toAnswer` in decisions/rules.ts for a Choice: the weights normalised by the largest, then
/// by their sum, the likeliest option its answer.
fn choice(id: &str, names: &[&str], weights: &[f64]) -> Value {
    let top = weights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let raw: Vec<f64> = weights
        .iter()
        .map(|w| if top > 0.0 { w / top } else { 1.0 })
        .collect();
    let total = raw.iter().fold(0.0, |a, b| a + b);
    let ps: Vec<f64> = raw.iter().map(|w| w / total).collect();
    let confidence = ps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let at = ps.iter().position(|p| *p == confidence).unwrap_or(0);
    let probabilities: serde_json::Map<String, Value> = names
        .iter()
        .zip(&ps)
        .map(|(n, p)| ((*n).to_owned(), json!(p)))
        .collect();
    json!({"id": id, "kind": "Choice", "answer": names[at], "probabilities": probabilities, "confidence": confidence})
}

/// What `checkGuardrail` answers: the verdict, why, and the Decision behind it.
pub struct Check {
    pub verdict: String,
    pub reason: String,
    pub decision: Value,
}

impl Check {
    /// `{verdict, reason, decision}`, the error's details when it stops an action.
    pub fn value(&self) -> Value {
        json!({"verdict": self.verdict, "reason": self.reason, "decision": self.decision})
    }
}

/// `checkGuardrail` on `text` in `project` (none for a bare check): a known secret or one of
/// the profile's keys, or a destructive command, blocks; a level not `normal`, or one that cannot
/// be read, asks; else it allows. Always `Some`: callers still take an Option.
pub fn check(call: &Call, text: &str, project: Option<&str>) -> Option<Check> {
    Some(checked(call, text, project))
}

/// configIfAny: a config that does not read holds no keys.
fn config(call: &Call) -> Option<Value> {
    crate::profile::config::read(Path::new(&crate::profile::context::path_of(call, "config")))
        .ok()
        .flatten()
}

/// The secret `text` holds, as the check names it: one of a known shape, or a key of the profile.
pub(crate) fn secret(call: &Call, text: &str) -> Option<String> {
    held(config(call).as_ref(), text)
}

fn held(config: Option<&Value>, text: &str) -> Option<String> {
    if let Some(shape) = crate::decisions::guardrail::patterns::secret(text) {
        return Some(shape.to_owned());
    }
    secrets(config)?
        .iter()
        .any(|s| s.encode_utf16().count() >= 4 && text.contains(s.as_str()))
        .then(|| "one of the profile's keys".to_owned())
}

fn checked(call: &Call, text: &str, project: Option<&str>) -> Check {
    let started = crate::shared::state::now_ms();
    let config = config(call);
    let secret = held(config.as_ref(), text);
    let destructive = crate::decisions::guardrail::patterns::destructive_command(text);
    let level = match project {
        None => Some("normal".to_owned()),
        Some(name) => level(call, name),
    };
    // guardRules: a match, then a level not `normal`, then the fallback; reasonOf's order.
    let weights = if secret.is_some() || destructive.is_some() {
        [1.0, 4.0, 95.0]
    } else if level.as_deref() != Some("normal") {
        [4.0, 95.0, 1.0]
    } else {
        [95.0, 4.0, 1.0]
    };
    let harmful = if weights[2] == 95.0 { 0.95 } else { 0.05 };
    let reason = if let Some(s) = &secret {
        format!("the text holds {s}")
    } else if let Some(d) = destructive {
        format!("the text holds a destructive command ({d})")
    } else if level.as_deref() == Some("strict") {
        format!(
            "project {} has guardrail: strict",
            project.unwrap_or_default()
        )
    } else if level.is_none() {
        format!(
            "project {}'s guardrail level cannot be read",
            project.unwrap_or_default()
        )
    } else {
        "the text holds no secret and no destructive command".to_owned()
    };
    let verdict = choice("verdict", &["allow", "ask", "block"], &weights);
    let decision = json!({
        "questions": [
            {"kind": "Choice", "id": "verdict", "options": ["allow", "ask", "block"]},
            {"kind": "Noul", "id": "secret-or-destructive", "statement": "This text contains a secret or a destructive instruction"},
        ],
        "answers": [
            verdict,
            {"id": "secret-or-destructive", "kind": "Noul", "answer": harmful > 0.5, "probabilities": harmful},
        ],
        "backend": "rules",
        "at": crate::shared::state::iso(started),
        "latencyMs": crate::shared::state::now_ms() - started,
    });
    let verdict = verdict["answer"].as_str().unwrap_or_default().to_owned();
    Check {
        verdict,
        reason,
        decision,
    }
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let c = checked(call, call.arg("text"), call.values.value("project"));
    let text = format!("{}: {}", c.verdict, c.reason);
    Some(say_data(call.json, &c.value(), &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_normalises_as_to_answer_does() {
        let a = choice("verdict", &["allow", "ask", "block"], &[95.0, 4.0, 1.0]);
        assert_eq!(a["answer"], "allow");
        assert_eq!(a["confidence"].to_string(), "0.9500000000000001");
        assert_eq!(a["probabilities"]["ask"].to_string(), "0.04");
    }
}
