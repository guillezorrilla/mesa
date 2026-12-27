//! The System One backend (decisions/systemone.ts `systemOneBackend`): Faro's questions over the
//! wire format Jev (TypeSafe) and CLEF (Cloudflare Workers AI) both answer, each wire answer mapped
//! to Faro's shape. Only the URL, the model id and Cloudflare's envelope differ.

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::shared::formats::js_json::number;
use crate::shared::net::http::{TIMED_OUT, encode_uri_component, request_within};

/// Each provider is pinned to the model used to calibrate its thresholds.
pub(crate) fn model_id(provider: &str) -> &'static str {
    if provider == "clef" {
        "clef"
    } else {
        "jev-1.16.0"
    }
}

/// One call's result (`SystemOneReply`): Faro's answers, the model id that answered, its input
/// tokens and list price.
pub struct Reply {
    pub answers: Vec<Value>,
    pub model: String,
    pub input_tokens: Option<f64>,
    pub cost_usd: Option<f64>,
}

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

/// rules.ts `namesOf`: a Choice's options or a Score's levels.
pub fn names_of(q: &Value) -> Vec<&str> {
    let list = if q["kind"] == "Choice" {
        &q["options"]
    } else {
        &q["levels"]
    };
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// `q.criteria?.[name]`: an own string, else what a plain object's lookup finds (Object.prototype's
/// functions, which JSON.stringify leaves out of an object and writes as null in an array).
fn criterion<'a>(q: &'a Value, name: &str) -> Option<Option<&'a Value>> {
    let criteria = q.get("criteria")?;
    match criteria.get(name) {
        Some(v) => Some(Some(v)),
        None if crate::shared::formats::js_json::PROTO.contains(&name) => Some(None),
        None => None,
    }
}

/// `wireQuestion`: Faro's wording when given, else the bare names (`null` descriptions).
pub fn wire_question(q: &Value) -> Value {
    if q["kind"] == "Noul" {
        let mut out = json!({"type": "noul", "instructions": q["statement"]});
        if let Some(c) = q.get("criteria") {
            out["criteria"] = c.clone();
        }
        return out;
    }
    let names = names_of(q);
    let score = q["kind"] == "Score";
    let instructions = q.get("instructions").cloned().unwrap_or_else(|| {
        json!(format!(
            "Pick the {}.",
            if score { "level" } else { "option" }
        ))
    });
    if score {
        let criteria: Vec<Value> = names
            .iter()
            .map(|n| match criterion(q, n) {
                Some(Some(v)) => v.clone(),
                Some(None) => Value::Null,
                None => json!(n),
            })
            .collect();
        return json!({"type": "score", "instructions": instructions, "criteria": criteria});
    }
    let mut criteria = Map::new();
    for n in &names {
        match criterion(q, n) {
            Some(Some(v)) => {
                criteria.insert((*n).into(), v.clone());
            }
            Some(None) => {
                criteria.remove(*n);
            }
            None => {
                criteria.insert((*n).into(), Value::Null);
            }
        }
    }
    json!({"type": "choice", "instructions": instructions, "criteria": crate::shared::formats::js_json::object_order(criteria)})
}

/// `normalised`: probabilities `ps` (one per name) scaled to sum to 1, or `None`.
fn normalised(ps: &[Option<f64>]) -> Option<Vec<f64>> {
    if ps.iter().any(|p| p.is_none_or(|p| p < 0.0)) {
        return None;
    }
    let total = ps.iter().fold(0.0, |sum, p| sum + p.unwrap_or(0.0));
    if !(total > 0.99 && total < 1.01) {
        return None;
    }
    Some(ps.iter().map(|p| p.unwrap_or(0.0) / total).collect())
}

/// A wire record's own number at `key`; `__proto__` a record never holds as its own.
fn own(map: &Value, key: &str) -> Option<f64> {
    if key == "__proto__" {
        return None;
    }
    map.get(key)?.as_f64()
}

/// `toFaro`: one wire answer as Faro's Answer, or `None` when it does not answer `q`.
fn to_faro(q: &Value, wire: &Value) -> Option<Value> {
    let id = &q["id"];
    if q["kind"] == "Noul" {
        let p = wire["noul"].as_f64().filter(|_| wire["type"] == "noul")?;
        if !(0.0..=1.0).contains(&p) {
            return None;
        }
        return Some(
            json!({"id": id, "kind": "Noul", "answer": p > 0.5, "probabilities": number(p)}),
        );
    }
    let names = names_of(q);
    let confidence = number(wire["confidence"].as_f64()?.clamp(0.0, 1.0));
    let probabilities = |ps: Vec<f64>| {
        let map: Map<String, Value> = names
            .iter()
            .zip(ps)
            .map(|(n, p)| ((*n).to_owned(), number(p)))
            .collect();
        Value::Object(crate::shared::formats::js_json::object_order(map))
    };
    if q["kind"] == "Choice" {
        let choice = wire["choice"]
            .as_str()
            .filter(|_| wire["type"] == "choice")?;
        let at = names.iter().position(|n| *n == choice)?;
        let ps = normalised(
            &names
                .iter()
                .map(|n| own(&wire["probabilities"], n))
                .collect::<Vec<_>>(),
        )?;
        let top = ps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if ps[at] < top - 1e-3 {
            return None;
        }
        return Some(
            json!({"id": id, "kind": "Choice", "answer": choice, "probabilities": probabilities(ps), "confidence": confidence}),
        );
    }
    if wire["type"] != "score" {
        return None;
    }
    let ps = normalised(
        &(0..names.len())
            .map(|i| own(&wire["probabilities"], &i.to_string()))
            .collect::<Vec<_>>(),
    )?;
    let score = wire["score"].as_f64()?;
    let last = (names.len() - 1) as f64;
    if score < 0.0 || score > last {
        return None;
    }
    Some(
        json!({"id": id, "kind": "Score", "answer": number(score / last), "probabilities": probabilities(ps), "confidence": confidence}),
    )
}

/// `systemOneBackend({provider: model, key, accountId: account, ...}).answer(state, questions)`
/// within `seconds`: `state` is the text sent (a string, or the JSON of anything else). `None`
/// when curl does not run, or for a key this port does not send as fetch does.
pub fn ask(
    model: &str,
    key: &str,
    account: Option<&str>,
    state: &str,
    questions: &[Value],
    seconds: u64,
) -> Option<Result<Reply, Failure>> {
    if let Err(refused) = crate::profile::managed::rules::on("decisions.models") {
        return Some(Err(refused));
    }
    let clef = model == "clef";
    let label = if clef { "CLEF" } else { "Jev" };
    let id = model_id(model);
    let url = if clef {
        let account = encode_uri_component(account.unwrap_or_default());
        format!(
            "https://api.cloudflare.com/client/v4/accounts/{account}/ai/run/@cf/cloudflare/clef"
        )
    } else {
        "https://api.typesafe.ai/v1/systemone".to_owned()
    };
    let wire: Map<String, Value> = questions
        .iter()
        .map(|q| {
            (
                q["id"].as_str().unwrap_or_default().to_owned(),
                wire_question(q),
            )
        })
        .collect();
    let body = json!({"state": state, "model": id, "questions": crate::shared::formats::js_json::object_order(wire)});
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
    let body = crate::shared::formats::js_json::compact(&body);
    let response = match request_within("POST", &url, &headers, Some(&body), Some(seconds))? {
        Err(why) if why == TIMED_OUT => {
            let message = format!("{label} did not answer within {}000 ms", seconds);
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
    let mut answers = Vec::new();
    for q in questions {
        let qid = q["id"].as_str().unwrap_or_default();
        let wire = (qid != "__proto__")
            .then(|| reply["answers"].get(qid))
            .flatten();
        match wire.and_then(|w| to_faro(q, w)) {
            Some(a) => answers.push(a),
            None => {
                return Some(Err(Failure::internal(format!(
                    "{label} did not answer {qid}"
                ))));
            }
        }
    }
    let input_tokens = reply["usage"]["input_tokens"].as_f64();
    // PROVIDERS' usdPerMInput: Jev's one price, CLEF's by the model id asked.
    let per_m = if clef { 0.24 } else { 0.042 };
    Some(Ok(Reply {
        answers,
        model: reply["model"].as_str().unwrap_or_default().to_owned(),
        input_tokens,
        cost_usd: input_tokens.map(|t| (t * per_m) / 1e6),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_answers_as_faro_reads_them() {
        let q = json!({"kind": "Choice", "id": "s", "options": ["a", "b"]});
        let w = json!({"type": "choice", "choice": "a", "probabilities": {"a": 0.6, "b": 0.4}, "confidence": 1.5});
        let a = to_faro(&q, &w).unwrap();
        assert_eq!(a["confidence"], 1);
        let w = json!({"type": "choice", "choice": "b", "probabilities": {"a": 0.6, "b": 0.4}, "confidence": 0.5});
        assert!(to_faro(&q, &w).is_none());
        let s = json!({"kind": "Score", "id": "x", "levels": ["l", "m", "h"]});
        let w = json!({"type": "score", "score": 1, "probabilities": {"0": 0.2, "1": 0.6, "2": 0.2}, "confidence": 0.6});
        assert_eq!(to_faro(&s, &w).unwrap()["answer"], 0.5);
        let n = json!({"kind": "Noul", "id": "n", "statement": "s"});
        assert!(to_faro(&n, &json!({"type": "noul", "noul": 1.2})).is_none());
        assert_eq!(wire_question(&q)["criteria"], json!({"a": null, "b": null}));
    }
}
