//! `mesa guardrail check` (decisions/guardrail.ts `checkGuardrail` through faro.ts): the rules'
//! verdict on a text, recorded nowhere. A text that could match one of guardrail-patterns.ts's
//! patterns goes to the original, which runs them; so does a config or a project file this port
//! cannot judge.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::say_data;

/// Whether `b` is a JS `\w` byte (no `u` flag): ASCII letters, digits and `_`.
fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Whether `name` stands in `text` as `\bname` followed by a non-word character or the end,
/// the start every command pattern needs.
fn command_word(text: &str, name: &str) -> bool {
    let t = text.as_bytes();
    text.match_indices(name).any(|(i, _)| {
        let end = i + name.len();
        (i == 0 || !word(t[i - 1])) && (end == t.len() || !word(t[end]))
    })
}

/// Whether `text` might match a SECRET_PATTERNS or DESTRUCTIVE_PATTERNS entry: each pattern's
/// literal parts all present. shortcut: a text that passes this goes to the original, so a
/// mention of `git push` costs a Node start; port the patterns if that path gets hot.
fn could_match(text: &str) -> bool {
    let has = |s: &str| text.contains(s);
    let secret = has("sk-")
        || ["ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_"]
            .iter()
            .any(|s| has(s))
        || has("AKIA")
        || has("ASIA")
        || has("xox")
        || has("k_live_")
        || has("AIza")
        || (has("-----BEGIN ") && has("PRIVATE KEY-----"));
    let destructive = (command_word(text, "rm") && has("-"))
        || (command_word(text, "git") && (has("push") || has("reset") || has("clean")))
        || has("DROP")
        || has("TRUNCATE")
        || (has("mkfs") && has("/dev/"))
        || (command_word(text, "dd") && has("of=/dev/"))
        || (has("chmod") && has("777"))
        || ((has("curl") || has("wget")) && has("|"))
        || has(":(");
    secret || destructive
}

/// `secrets` in context.ts: each key's stored value and what its `env:` reference resolves to
/// (`resolveKey`); none without a config.
fn secrets(config: Option<&Value>) -> Option<Vec<String>> {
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
        crate::projects::project(dir)?["guardrail"]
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

/// What guardRules weigh for `text` in `project`: the verdict's weights, the Noul's
/// probability, and the reason (checkGuardrail's state); `None` for the original to judge.
pub fn rules(call: &Call, text: &str, project: Option<&str>) -> Option<([f64; 3], f64, String)> {
    if could_match(text) {
        return None;
    }
    let config = crate::config::load(Path::new(&crate::profile::path(call, "config")?))?;
    let held = secrets(config.as_ref())?
        .iter()
        .any(|s| s.encode_utf16().count() >= 4 && text.contains(s.as_str()));
    let level = match project {
        None => Some("normal".to_owned()),
        Some(name) => level(call, name)?,
    };
    // guardRules: a key the text holds, then a level not `normal`, then the fallback.
    Some(if held {
        (
            [1.0, 4.0, 95.0],
            0.95,
            "the text holds one of the profile's keys".to_owned(),
        )
    } else {
        match level.as_deref() {
            Some("normal") => (
                [95.0, 4.0, 1.0],
                0.05,
                "the text holds no secret and no destructive command".to_owned(),
            ),
            Some("strict") => (
                [4.0, 95.0, 1.0],
                0.05,
                format!("project {} has guardrail: strict", project?),
            ),
            Some(_) => return None,
            None => (
                [4.0, 95.0, 1.0],
                0.05,
                format!("project {}'s guardrail level cannot be read", project?),
            ),
        }
    })
}

/// `checkGuardrail`: the verdict, why in words, and the Decision behind it; `None` for the
/// original to judge.
pub fn check(call: &Call, text: &str, project: Option<&str>) -> Option<(String, String, Value)> {
    let started = crate::state::now_ms();
    let (weights, harmful, reason) = rules(call, text, project)?;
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
    Some((verdict["answer"].as_str()?.to_owned(), reason, decision))
}

/// What may let an action past the guardrail (guardrail.ts `Overrides`); `confirm`: a person
/// can be asked, on a terminal and without --json.
pub struct Overrides {
    pub force: bool,
    pub yes: bool,
    pub confirm: bool,
}

/// What `gate` settled: the Decision, for the action's receipt, and the override that let the
/// action through (none when allowed), or guardrail_blocked's message and details.
pub struct Gated {
    pub decision: Value,
    pub passed: Result<Option<&'static str>, (String, Value)>,
}

/// The first letter up: a reason as a sentence.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// confirm.ts `terminalConfirm`: `question [y/N] ` on stderr, one line of stdin; y or yes is yes,
/// anything else, or no answer, is no.
fn confirmed(question: &str) -> bool {
    use std::io::Write;
    eprint!("{question} [y/N] ");
    let _ = std::io::stderr().flush();
    let mut reply = String::new();
    std::io::stdin().read_line(&mut reply).is_ok_and(|n| n > 0) && yes(&reply)
}

/// `/^y(es)?$/i` on the trimmed reply.
fn yes(reply: &str) -> bool {
    matches!(
        crate::schema::js_trim(reply).to_ascii_lowercase().as_str(),
        "y" | "yes"
    )
}

/// faro.ts `gate` with a recorder (passGuardrail): an allow goes on; `force` passes anything,
/// `yes` or a person's yes an ask; a stop or an override goes to the Decision log. `None` for
/// the original to judge.
pub fn gate(
    call: &Call,
    action: &str,
    target: &str,
    text: &str,
    project: Option<&str>,
    overrides: &Overrides,
) -> Option<Gated> {
    let (verdict, reason, decision) = check(call, text, project)?;
    let dir = crate::profile::path(call, "decisionLog")?;
    let probabilities = decision["answers"][0]["probabilities"].clone();
    let logged = |override_: Option<&'static str>| {
        let mut entry = serde_json::Map::new();
        let session = crate::profile::is_session_id(target).then(|| json!(target));
        entry.insert("site".into(), json!("guardrail"));
        entry.insert("session".into(), session.unwrap_or(Value::Null));
        entry.insert("project".into(), project.map_or(Value::Null, |p| json!(p)));
        entry.insert(
            "question".into(),
            json!(format!("Is it safe to {action} this?")),
        );
        entry.insert("rules".into(), json!(verdict));
        entry.insert("answer".into(), json!(verdict));
        entry.insert("by".into(), json!("rules"));
        let status = if override_.is_some() {
            "overridden"
        } else {
            "blocked"
        };
        entry.insert("status".into(), json!(status));
        entry.insert("changed".into(), json!(true));
        entry.insert("probabilities".into(), probabilities.clone());
        entry.insert("reason".into(), json!(reason));
        if let Some(o) = override_ {
            entry.insert("override".into(), json!(o));
        }
        crate::decision_log::append(Path::new(&dir), entry);
    };
    let passed = if verdict == "allow" {
        Ok(None)
    } else {
        let through = |o: &'static str| {
            logged(Some(o));
            Ok(Some(o))
        };
        let blocked = |message: String| {
            logged(None);
            let details = json!({"verdict": verdict, "reason": reason, "decision": decision});
            Err((message, details))
        };
        if overrides.force {
            through("force")
        } else if verdict == "block" {
            blocked(format!(
                "blocked: {reason}; pass --force to {action} it anyway"
            ))
        } else if overrides.yes {
            through("yes")
        } else if !overrides.confirm {
            blocked(format!(
                "the guardrail asks first: {reason}; pass --yes to {action} it"
            ))
        } else if confirmed(&format!("{}. {} it?", sentence(&reason), sentence(action))) {
            through("confirmed")
        } else {
            blocked(format!("declined: {reason}"))
        }
    };
    Some(Gated { decision, passed })
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let text = call.one("text")?;
    let (verdict, reason, decision) = check(call, text, call.values.value("project"))?;
    let data = json!({"verdict": verdict, "reason": reason, "decision": decision});
    Some(say_data(call.json, &data, &format!("{verdict}: {reason}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_passes_and_command_shapes_go_to_the_original() {
        assert!(!could_match("hello"));
        assert!(!could_match("open the github page and format the table"));
        assert!(could_match("then git push --force origin main"));
        assert!(could_match("rm -rf ~/"));
        assert!(could_match("token ghp_abc"));
        assert!(!command_word("rmdir x", "rm"));
        assert!(command_word("x; rm -r", "rm"));
    }

    #[test]
    fn choice_normalises_as_to_answer_does() {
        let a = choice("verdict", &["allow", "ask", "block"], &[95.0, 4.0, 1.0]);
        assert_eq!(a["answer"], "allow");
        assert_eq!(a["confidence"].to_string(), "0.9500000000000001");
        assert_eq!(a["probabilities"]["ask"].to_string(), "0.04");
    }

    #[test]
    fn a_yes_is_y_or_yes_in_any_case() {
        assert!(yes(" Yes\n") && yes("y\n") && !yes("yep\n") && !yes("\n"));
        assert_eq!(
            sentence("project x has guardrail: strict"),
            "Project x has guardrail: strict"
        );
    }
}
