//! The guardrail in front of an external action (decisions/guardrail.ts `passGuardrail`, through
//! faro.ts `guardrail.gate` with a recorder): it goes on when allowed, past an ask with `--yes` or
//! a person's yes at the terminal, and past a block or an ask with `--force`; otherwise it is
//! guardrail_blocked. A stop or an override goes to the Decision log (decisions/log.ts `append`),
//! and the Decision to the action's receipt (receipts/schema.ts `decisionEntries`).

use std::io::{BufRead, IsTerminal, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::guardrail::Check;

/// What the gate let through, or its refusal.
pub enum Gate {
    /// Through, with the override that let it (`yes`, `confirmed`, `force`), none on an allow.
    Through(Option<&'static str>),
    /// guardrail_blocked, its message (the check is its details).
    Blocked(String),
}

/// `passGuardrail` for `action` on `target` with `text` in `project`: the check and how it went;
/// `None` when the check is the original's (before anything is written).
pub fn pass(
    call: &Call,
    action: &str,
    target: &str,
    text: &str,
    project: Option<&str>,
) -> Option<(Check, Gate)> {
    let check = crate::guardrail::check(call, text, project)?;
    if check.verdict == "allow" {
        return Some((check, Gate::Through(None)));
    }
    let given = |flag: &str| call.values.given(flag);
    let reason = check.reason.clone();
    let log = |how: Option<&str>| log(call, action, target, project, &check, how);
    let gate = if given("force") {
        log(Some("force"));
        Gate::Through(Some("force"))
    } else if check.verdict == "block" {
        log(None);
        Gate::Blocked(format!(
            "blocked: {reason}; pass --force to {action} it anyway"
        ))
    } else if given("yes") {
        log(Some("yes"));
        Gate::Through(Some("yes"))
    } else if call.json || !std::io::stdin().is_terminal() {
        log(None);
        Gate::Blocked(format!(
            "the guardrail asks first: {reason}; pass --yes to {action} it"
        ))
    } else if confirm(&format!("{}. {} it?", sentence(&reason), sentence(action))) {
        log(Some("confirmed"));
        Gate::Through(Some("confirmed"))
    } else {
        log(None);
        Gate::Blocked(format!("declined: {reason}"))
    };
    Some((check, gate))
}

/// The first letter up.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// confirm.ts `terminalConfirm`: `<question> [y/N] ` on stderr, one line of stdin; y or yes is
/// yes, anything else, or no line, is no.
fn confirm(question: &str) -> bool {
    let _ = write!(std::io::stderr(), "{question} [y/N] ");
    let mut line = String::new();
    match std::io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => false,
        Ok(_) => {
            let reply = crate::schema::js_trim(&line).to_ascii_lowercase();
            reply == "y" || reply == "yes"
        }
    }
}

/// The Decision log line of a stop or an override (`logged`), best effort.
fn log(
    call: &Call,
    action: &str,
    target: &str,
    project: Option<&str>,
    check: &Check,
    how: Option<&str>,
) {
    let Some(dir) = crate::profile::path(call, "decisionLog") else {
        return;
    };
    let ms = crate::state::now_ms();
    let at = crate::state::iso(ms);
    let Some(id) = crate::receipt_write::ulid(ms) else {
        return;
    };
    let mut line = Map::new();
    line.insert("id".into(), json!(id));
    line.insert("at".into(), json!(at));
    line.insert("site".into(), json!("guardrail"));
    let session = crate::profile::is_session_id(target).then_some(target);
    line.insert("session".into(), json!(session));
    line.insert("project".into(), json!(project));
    line.insert(
        "question".into(),
        json!(format!("Is it safe to {action} this?")),
    );
    line.insert("rules".into(), json!(check.verdict));
    line.insert("answer".into(), json!(check.verdict));
    line.insert("by".into(), json!("rules"));
    line.insert(
        "status".into(),
        json!(if how.is_some() {
            "overridden"
        } else {
            "blocked"
        }),
    );
    line.insert("changed".into(), json!(true));
    line.insert(
        "probabilities".into(),
        check.decision["answers"][0]["probabilities"].clone(),
    );
    line.insert("reason".into(), json!(check.reason));
    if let Some(how) = how {
        line.insert("override".into(), json!(how));
    }
    let text = format!("{}\n", crate::js_json::compact(&Value::Object(line)));
    let _ = std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir);
    let file = Path::new(&dir).join(format!("{}.jsonl", &at[..7]));
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(file)
        .and_then(|mut f| f.write_all(text.as_bytes()));
}

/// `sixDecimals`: every number to 6 decimals.
fn six(v: &Value) -> Value {
    match v {
        Value::Number(n) => json!((n.as_f64().unwrap_or(0.0) * 1e6).round() / 1e6),
        Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), six(v))).collect()),
        other => other.clone(),
    }
}

/// `decisionEntries`: one entry per answer, its numbers to 6 decimals, with its backend.
pub fn entries(decision: &Value) -> Vec<Value> {
    let backend = &decision["backend"];
    decision["answers"]
        .as_array()
        .map(|answers| {
            answers
                .iter()
                .map(|a| {
                    let mut e = Map::new();
                    // DecisionSchema's order: the question, the answer's fields, its backend.
                    e.insert("question".into(), a["id"].clone());
                    for (k, v) in a.as_object().into_iter().flatten() {
                        if k != "id" {
                            e.insert(k.clone(), six(v));
                        }
                    }
                    e.insert("backend".into(), backend.clone());
                    Value::Object(e)
                })
                .collect()
        })
        .unwrap_or_default()
}
