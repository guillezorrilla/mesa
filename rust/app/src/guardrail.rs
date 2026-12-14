//! The guardrail (decisions/guardrail.ts `checkGuardrail` through faro.ts): its verdict on a text,
//! from guardrail_patterns.rs's secrets and destructive commands, the profile's keys and the
//! project's level; `mesa guardrail check` prints it, recorded nowhere. A project file this port
//! cannot judge goes to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::say_data;

/// `secrets` in context.ts: each key's stored value and what its `env:` reference resolves to
/// (`resolveKey`); none without a config.
pub(crate) fn secrets(config: Option<&Value>) -> Option<Vec<String>> {
    let Some(keys) = config.map(|c| c["keys"].as_object()) else {
        return Some(Vec::new());
    };
    let mut out = Vec::new();
    for value in keys?.values() {
        let value = value.as_str()?;
        out.push(value.to_owned());
        match value.strip_prefix("env:") {
            // A name no environment can hold resolves to nothing, as `env[name]` does.
            Some(name) if name.is_empty() || name.contains(['=', '\0']) => {}
            Some(name) => {
                if let Some(resolved) = std::env::var_os(name) {
                    out.push(resolved.into_string().ok()?);
                }
            }
            None => out.push(value.to_owned()),
        }
    }
    Some(out)
}

/// faro.ts's `level`: the project's `guardrail` from its mesa.yaml through the registry,
/// `Some(None)` when it cannot be read; `None` for the original to judge.
fn level(call: &Call, project: &str) -> Option<Option<String>> {
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let Some(entry) = registry.iter().find(|e| e["name"] == project) else {
        return Some(None);
    };
    let dir = entry["path"].as_str()?;
    if !Path::new(dir).join("mesa.yaml").exists() {
        return Some(None);
    }
    Some(Some(
        crate::projects::project_full(dir)?.ok()?["guardrail"]
            .as_str()?
            .to_owned(),
    ))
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
/// be read, asks; else it allows. `None` for the original to judge.
pub fn check(call: &Call, text: &str, project: Option<&str>) -> Option<Check> {
    let started = crate::state::now_ms();
    let config = crate::config::load(Path::new(&crate::profile::path(call, "config")?))?;
    let held = secrets(config.as_ref())?
        .iter()
        .any(|s| s.encode_utf16().count() >= 4 && text.contains(s.as_str()));
    let secret = crate::guardrail_patterns::secret(text)
        .map(str::to_owned)
        .or_else(|| held.then(|| "one of the profile's keys".to_owned()));
    let destructive = crate::guardrail_patterns::destructive_command(text);
    let level = match project {
        None => Some("normal".to_owned()),
        Some(name) => level(call, name)?,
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
        format!("project {} has guardrail: strict", project?)
    } else if level.is_none() {
        format!("project {}'s guardrail level cannot be read", project?)
    } else if level.as_deref() != Some("normal") {
        return None;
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
        "at": crate::state::iso(started),
        "latencyMs": crate::state::now_ms() - started,
    });
    let verdict = verdict["answer"].as_str()?.to_owned();
    Some(Check {
        verdict,
        reason,
        decision,
    })
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let c = check(call, call.one("text")?, call.values.value("project"))?;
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
