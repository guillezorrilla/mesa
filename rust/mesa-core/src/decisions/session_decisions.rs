//! A session's decision assistance file (decisions/session-decisions.ts): `sessions/decisions/<id>.json`,
//! whether it is turned off, its recent use and its ready answers, read as SessionDecisionsSchema
//! reads it.

use serde_json::{Map, Value, json};

const SITES: [&str; 4] = ["supervision", "relevance", "next-step", "evidence"];
const MODES: [&str; 2] = ["automatic", "on-demand"];
const STATUSES: [&str; 3] = ["accepted", "abstained", "unavailable"];
/// UseSchema's fields, in the order its `pick` gives them, after `at`.
const USE: [&str; 11] = [
    "at",
    "site",
    "mode",
    "status",
    "model",
    "margin",
    "latencyMs",
    "inputTokens",
    "costUsd",
    "cached",
    "reason",
];
pub const EVALUATION: [&str; 14] = [
    "site",
    "mode",
    "status",
    "experimental",
    "answer",
    "probabilities",
    "margin",
    "acceptAt",
    "model",
    "inputTokens",
    "reason",
    "latencyMs",
    "costUsd",
    "cached",
];

fn time(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str)
        .is_some_and(crate::shared::formats::schema::iso_datetime)
}

/// The fields EvaluationSchema and UseSchema share, each of its type when present.
fn common(m: &Map<String, Value>) -> bool {
    let one = |k: &str, set: &[&str]| {
        m.get(k)
            .and_then(Value::as_str)
            .is_some_and(|v| set.contains(&v))
    };
    let opt = |k: &str, ok: fn(&Value) -> bool| m.get(k).is_none_or(ok);
    one("site", &SITES)
        && one("mode", &MODES)
        && one("status", &STATUSES)
        && m.get("latencyMs").is_some_and(Value::is_number)
        && opt("model", Value::is_string)
        && opt("margin", Value::is_number)
        && opt("inputTokens", Value::is_number)
        && opt("costUsd", Value::is_number)
        && opt("reason", Value::is_string)
        && opt("cached", |v| *v == Value::Bool(true))
}

fn evaluation(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    let opt = |k: &str, ok: fn(&Value) -> bool| m.get(k).is_none_or(ok);
    m.keys().all(|k| EVALUATION.contains(&k.as_str()))
        && common(m)
        && opt("experimental", |v| *v == Value::Bool(true))
        && opt("answer", |v| v.is_string() || v.is_boolean())
        && opt("probabilities", |v| {
            v.is_number()
                || v.as_object()
                    .is_some_and(|p| p.values().all(Value::is_number))
        })
        && opt("acceptAt", Value::is_number)
}

fn use_entry(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    m.keys().all(|k| USE.contains(&k.as_str())) && time(m.get("at")) && common(m)
}

fn ready_entry(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    m.keys()
        .all(|k| ["key", "at", "evaluation"].contains(&k.as_str()))
        && m.get("key").is_some_and(Value::is_string)
        && time(m.get("at"))
        && m.get("evaluation").is_some_and(evaluation)
}

/// SessionDecisionsSchema: whether `v` passes.
pub fn valid(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    let list = |k: &str, max: usize, ok: fn(&Value) -> bool| {
        m.get(k)
            .and_then(Value::as_array)
            .is_some_and(|a| a.len() <= max && a.iter().all(ok))
    };
    m.keys()
        .all(|k| ["off", "seen", "use", "ready"].contains(&k.as_str()))
        && m.get("off").is_none_or(|o| *o == Value::Bool(true))
        && m.get("seen").is_none_or(|s| {
            s.as_object().is_some_and(|s| {
                s.keys().all(|k| k == "tool" || k == "advice") && s.values().all(|t| time(Some(t)))
            })
        })
        && list("use", 20, use_entry)
        && list("ready", 16, ready_entry)
}

/// A use as UseSchema outputs it: its fields in the schema's order.
pub fn use_data(u: &Value) -> Value {
    let mut out = Map::new();
    for k in USE {
        if let Some(v) = u.get(k) {
            out.insert(k.into(), crate::shared::formats::js_json::normalize(v));
        }
    }
    Value::Object(out)
}

/// `sessionDecisions(...).read()`: the session's state, empty with no file; `Err` with core's
/// invalid_config message for a file that is not JSON. `None` for a file that does not pass the
/// schema (core's wording of the first issue is the original's) or that this port cannot parse.
pub fn read(dir: &str, id: &str) -> Option<Result<Value, String>> {
    let file = format!("{dir}/{id}.json");
    let Ok(bytes) = std::fs::read(&file) else {
        if std::path::Path::new(&file).exists() {
            return None;
        }
        return Some(Ok(json!({"use": [], "ready": []})));
    };
    let text = String::from_utf8(bytes).ok()?;
    let Some(value) = crate::shared::formats::js_json::parse(&text)? else {
        return Some(Err(format!("{file}: session decisions is not valid JSON")));
    };
    valid(&value).then_some(Ok(value))
}
