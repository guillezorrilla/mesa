//! `mesa decide` (cli decide.ts over decisions/faro.ts `decide`): Faro asked the questions on
//! stdin from outside, so no rules know them: the rules answer evenly (decide.ts, rules.ts
//! `toAnswer`), and the model the profile chose, if any, is always asked within the on-demand
//! deadline (decisions/systemone.rs); its failure leaves the rules' answers as `rules-fallback`. The
//! decision is kept as a decision receipt (receipts/write.rs), its scope as record-scope.ts
//! `recordScope` settles it.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::usage_error;
use crate::shared::formats::js_json::{number, object_order, to_fixed};

/// ON_DEMAND_MS: a call a person waits on.
pub(crate) const DEADLINE_S: u64 = 10;
const KINDS: &str = "Invalid discriminator value. Expected 'Choice' | 'Score' | 'Noul'";

type Issue = (String, String);

fn at(path: &str, more: &str) -> String {
    if path.is_empty() {
        more.to_owned()
    } else {
        format!("{path}.{more}")
    }
}

fn expected(path: &str, what: &str, v: Option<&Value>) -> Issue {
    (
        path.to_owned(),
        format!(
            "Invalid input: expected {what}, received {}",
            crate::shared::formats::schema::type_of(v)
        ),
    )
}

/// `z.string().min(1)`.
fn word(path: &str, v: Option<&Value>) -> Option<Issue> {
    match v {
        Some(Value::String(s)) if s.is_empty() => Some((
            path.to_owned(),
            "Too small: expected string to have >=1 characters".into(),
        )),
        Some(Value::String(_)) => None,
        other => Some(expected(path, "string", other)),
    }
}

/// options or levels: 2 to `max` distinct words.
fn names(path: &str, v: Option<&Value>, max: usize, what: &str) -> Option<Issue> {
    let Some(Value::Array(items)) = v else {
        return Some(expected(path, "array", v));
    };
    for (i, item) in items.iter().enumerate() {
        if let Some(issue) = word(&at(path, &i.to_string()), Some(item)) {
            return Some(issue);
        }
    }
    if items.len() < 2 {
        return Some((
            path.into(),
            "Too small: expected array to have >=2 items".into(),
        ));
    }
    if items.len() > max {
        return Some((
            path.into(),
            format!("Too big: expected array to have <={max} items"),
        ));
    }
    let distinct = items
        .iter()
        .enumerate()
        .all(|(i, x)| !items[..i].contains(x));
    (!distinct).then(|| (path.into(), format!("{what} must differ")))
}

/// `z.record(z.string(), z.string()).optional()`.
fn criteria(path: &str, v: Option<&Value>) -> Option<Issue> {
    match v {
        None => None,
        Some(Value::Object(map)) => object_order(map.clone())
            .iter()
            .find(|(_, x)| !x.is_string())
            .map(|(k, x)| expected(&at(path, k), "string", Some(x))),
        other => Some(expected(path, "record", other)),
    }
}

/// One question as QuestionSchema parses it: its fields in the shape's order, or the first issue.
fn question(path: &str, q: &Value) -> Result<Value, Issue> {
    let Value::Object(map) = q else {
        return Err(expected(path, "object", Some(q)));
    };
    let shape: &[&str] = match map.get("kind").and_then(Value::as_str) {
        Some("Choice") => &["kind", "id", "options", "instructions", "criteria"],
        Some("Score") => &["kind", "id", "levels", "instructions", "criteria"],
        Some("Noul") => &["kind", "id", "statement", "criteria"],
        _ => return Err((at(path, "kind"), KINDS.into())),
    };
    for field in shape {
        let v = map.get(*field);
        let p = at(path, field);
        let issue = match *field {
            "id" | "statement" => word(&p, v),
            "options" => names(&p, v, 255, "options"),
            "levels" => names(&p, v, 10, "levels"),
            "instructions" => v.and_then(|_| word(&p, v)),
            "criteria" => criteria(&p, v),
            _ => None,
        };
        if let Some(issue) = issue {
            return Err(issue);
        }
    }
    let unknown: Vec<String> = object_order(map.clone())
        .keys()
        .filter(|k| !shape.contains(&k.as_str()))
        .map(|k| format!("\"{k}\""))
        .collect();
    if !unknown.is_empty() {
        let s = if unknown.len() == 1 { "" } else { "s" };
        return Err((
            path.into(),
            format!("Unrecognized key{s}: {}", unknown.join(", ")),
        ));
    }
    let mut out = Map::new();
    for field in shape {
        if let Some(v) = map.get(*field) {
            let v = match v {
                Value::Object(c) => Value::Object(object_order(c.clone())),
                other => other.clone(),
            };
            out.insert((*field).into(), v);
        }
    }
    Ok(Value::Object(out))
}

/// `QuestionsSchema.safeParse`: the questions, or decide's usage message for the first issue.
pub fn questions(raw: Option<&Value>) -> Result<Vec<Value>, String> {
    let checked = || -> Result<Vec<Value>, Issue> {
        let Some(Value::Array(items)) = raw else {
            return Err(expected("", "array", raw));
        };
        if items.is_empty() {
            return Err((
                "".into(),
                "Too small: expected array to have >=1 items".into(),
            ));
        }
        let parsed = items
            .iter()
            .enumerate()
            .map(|(i, q)| question(&i.to_string(), q))
            .collect::<Result<Vec<_>, _>>()?;
        let ids: Vec<&Value> = parsed.iter().map(|q| &q["id"]).collect();
        if !ids.iter().enumerate().all(|(i, x)| !ids[..i].contains(x)) {
            return Err(("".into(), "question ids must differ".into()));
        }
        Ok(parsed)
    };
    checked().map_err(|(path, message)| {
        let path = if path.is_empty() {
            "(root)".into()
        } else {
            path
        };
        format!("invalid questions: {path}: {message}")
    })
}

/// rules.ts `toAnswer(question, undefined)`: the even answer no rules have an opinion on.
pub fn even(q: &Value) -> Value {
    let id = &q["id"];
    if q["kind"] == "Noul" {
        return json!({"id": id, "kind": "Noul", "answer": false, "probabilities": 0.5});
    }
    let names = crate::decisions::systemone::names_of(q);
    let raw = vec![1.0; names.len()];
    let total = raw.iter().fold(0.0, |a, b| a + b);
    let ps: Vec<f64> = raw.iter().map(|w| w / total).collect();
    let probabilities: Map<String, Value> = names
        .iter()
        .zip(&ps)
        .map(|(n, p)| ((*n).to_owned(), number(*p)))
        .collect();
    let probabilities = Value::Object(object_order(probabilities));
    let confidence = ps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if q["kind"] == "Choice" {
        return json!({"id": id, "kind": "Choice", "answer": names[0], "probabilities": probabilities, "confidence": number(confidence)});
    }
    let last = (names.len() - 1) as f64;
    let answer = ps
        .iter()
        .enumerate()
        .fold(0.0, |sum, (i, p)| sum + (p * i as f64) / last);
    json!({"id": id, "kind": "Score", "answer": number(answer), "probabilities": probabilities, "confidence": number(confidence)})
}

/// The chosen model's answers (models.ts `active(...).answer`), or why they cannot stand.
fn asked(
    profile: &str,
    config: &Value,
    model: &str,
    state: &Value,
    questions: &[Value],
    seconds: u64,
) -> Option<Result<crate::decisions::systemone::Reply, String>> {
    let key_name = if model == "clef" {
        "cloudflare"
    } else {
        "typesafe"
    };
    let key = match crate::profile::keyed::read_key(profile, key_name)? {
        Err(message) => return Some(Err(message)),
        Ok(None) => {
            return Some(Err(format!(
                "no {key_name} key: run mesa decisions key set {key_name}"
            )));
        }
        // A key Node holds with a lone surrogate goes out as fetch sends it: U+FFFD.
        Ok(Some((key, _))) => {
            String::from_utf16_lossy(&crate::shared::formats::js_json::units(&key)?)
        }
    };
    let account = config["decisions"]["cloudflareAccount"]
        .as_str()
        .filter(|a| !a.is_empty());
    if model == "clef" && account.is_none() {
        return Some(Err(
            "no Cloudflare account ID: run mesa decisions key set cloudflare --account <id>".into(),
        ));
    }
    let text = match state {
        Value::String(s) => s.clone(),
        other => crate::shared::formats::js_json::compact(other),
    };
    let reply = crate::decisions::systemone::ask(model, &key, account, &text, questions, seconds)?;
    Some(reply.map_err(|f| f.message))
}

/// record-scope.ts `recordScope`'s result: the project, the session and the acting one.
pub(crate) struct Scope {
    project: Option<String>,
    session: Option<Map<String, Value>>,
    actor: Option<Map<String, Value>>,
}

/// sessionProjects: the primary, then each additional one.
fn projects_of(r: &Map<String, Value>) -> Vec<String> {
    let mut out = vec![r["project"].as_str().unwrap_or_default().to_owned()];
    for a in r
        .get("additional")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        out.push(a["project"].as_str().unwrap_or_default().to_owned());
    }
    out
}

/// `recordScope`: `Err` with the answer when it refuses.
pub(crate) fn scope(
    call: &Call,
    project: Option<&str>,
    session: Option<&str>,
) -> Option<Result<Scope, ExitCode>> {
    let json = call.json;
    let profile = crate::profile::context::current(call);
    let dir = std::path::PathBuf::from(crate::profile::context::path_of(call, "sessions"));
    let Some((actor, _)) = crate::sessions::record::store::caller(&profile, &dir) else {
        let id = crate::profile::context::window_id().unwrap_or_default();
        return Some(Err(crate::cli::commands::unreadable(&dir, &id).answer(json)));
    };
    let on = |r: &Map<String, Value>, p: &str| projects_of(r).iter().any(|x| x == p);
    let session = match session.filter(|s| !s.is_empty()) {
        Some(id) => {
            if let Some(code) = crate::sessions::record::lookups::session(call, id) {
                return Some(Err(code));
            }
            match crate::sessions::record::store::get(&dir, id) {
                Some(record) => Some(record),
                None => {
                    let failure = crate::cli::commands::unreadable(&dir, id);
                    return Some(Err(failure.answer(json)));
                }
            }
        }
        // The caller's own session when it works on the project asked.
        None => actor
            .as_ref()
            .filter(|a| project.is_some_and(|p| on(a, p)))
            .cloned(),
    };
    let project = project.map(str::to_owned).or_else(|| {
        session
            .as_ref()
            .and_then(|s| s["project"].as_str())
            .filter(|p| *p != crate::sessions::record::store::GENERAL_PROJECT)
            .map(str::to_owned)
    });
    if let Some(p) = project.as_deref().filter(|p| !p.is_empty())
        && let Err(code) = crate::projects::registry::open_project(call, p)
    {
        return Some(Err(code));
    }
    if let (Some(s), Some(p)) = (
        &session,
        call.values.value("project").filter(|p| !p.is_empty()),
    ) && !on(s, p)
    {
        let message = format!(
            "session {} is on {}, not {p}",
            s["id"].as_str().unwrap_or_default(),
            projects_of(s).join(", ")
        );
        return Some(Err(usage_error(json, &message)));
    }
    Some(Ok(Scope {
        project,
        session,
        actor,
    }))
}

/// lib/format.ts `odds`.
fn odds(x: &Value) -> String {
    to_fixed(x.as_f64().unwrap_or(0.0), 2)
}

/// `mesa decide` once stdin is read.
pub fn answer(call: &Call, text: &str) -> Option<ExitCode> {
    let json = call.json;
    let Some(Some(input)) = crate::shared::formats::js_json::parse(text) else {
        return Some(usage_error(
            json,
            r#"stdin is not JSON: pipe {"state": ..., "questions": [...]}"#,
        ));
    };
    let state = match input.get("state").filter(|_| input.is_object()) {
        None | Some(Value::Null) => Value::Null,
        Some(s) => s.clone(),
    };
    let raw = input.get("questions").filter(|_| input.is_object());
    let flag = |name: &str| call.values.value(name);
    let scope = match scope(call, flag("project"), flag("session")) {
        Some(Ok(scope)) => scope,
        Some(Err(code)) => return Some(code),
        None => {
            return Some(crate::cli::output::fail(
                json,
                "internal",
                "the decision's scope could not be read",
            ));
        }
    };
    let rationale = flag("rationale").map(crate::shared::formats::schema::js_trim);
    if scope.project.as_deref().is_some_and(|p| !p.is_empty())
        && rationale.is_none_or(str::is_empty)
    {
        return Some(usage_error(json, "a project decision needs a rationale"));
    }
    // configIfAny: before init, or a config that does not read, the rules alone and no vault.
    let file = crate::profile::context::path_of(call, "config");
    let config = crate::profile::config::load(std::path::Path::new(&file)).flatten();
    let questions = match questions(raw) {
        Ok(q) => q,
        Err(message) => return Some(usage_error(json, &message)),
    };
    let Some(decision) = ask_unruled(call, config.as_ref(), &state, &questions, DEADLINE_S) else {
        let message = "the decision model's key or reply could not be read";
        return Some(crate::cli::output::fail(json, "internal", message));
    };
    // The recorder never fails the action: a receipt that cannot be kept is a warning.
    let kept = keep(
        call,
        config.as_ref(),
        &scope,
        rationale,
        &state,
        raw,
        &decision,
    )
    .unwrap_or((
        Value::Null,
        Some("no receipt: the receipt could not be written".into()),
    ));
    let rows: Vec<Vec<String>> = decision["answers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| {
            let answer = match &a["answer"] {
                Value::Number(_) => odds(&a["answer"]),
                Value::Bool(b) => b.to_string(),
                other => other.as_str().unwrap_or_default().to_owned(),
            };
            let last = if a["kind"] == "Noul" {
                format!("p {}", odds(&a["probabilities"]))
            } else {
                format!("confidence {}", odds(&a["confidence"]))
            };
            vec![
                a["id"].as_str().unwrap_or_default().to_owned(),
                a["kind"].as_str().unwrap_or_default().to_owned(),
                answer,
                last,
            ]
        })
        .collect();
    let refs: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let mut lines = crate::cli::columns::columns(&refs);
    let model_part = decision["model"]
        .as_str()
        .map_or(String::new(), |m| format!(", model {m}"));
    let cost = decision["costUsd"].as_f64().map_or(String::new(), |c| {
        format!(
            " (list price {})",
            crate::shared::formats::js_json::usd(c, Some(4))
        )
    });
    lines.push(format!(
        "backend {}{model_part}{cost}",
        decision["backend"].as_str().unwrap_or_default()
    ));
    Some(crate::receipts::write::recorded(
        json,
        decision,
        &lines.join("\n"),
        kept,
    ))
}

/// faro.ts `askUnruled`: the questions (already valid) answered evenly by the rules, then by the
/// model the profile chose, if any, within the on-demand deadline; the Decision.
pub(crate) fn ask_unruled(
    call: &Call,
    config: Option<&Value>,
    state: &Value,
    questions: &[Value],
    seconds: u64,
) -> Option<Value> {
    let started = crate::shared::state::now_ms();
    let mut decision = json!({
        "questions": questions,
        "answers": questions.iter().map(even).collect::<Vec<_>>(),
        "backend": "rules",
    });
    let model = config
        .as_ref()
        .and_then(|c| c["decisions"]["model"].as_str())
        .unwrap_or("none")
        .to_owned();
    if model != "none" {
        let profile = crate::profile::context::current(call);
        let config = config?;
        match asked(&profile, config, &model, state, questions, seconds)? {
            Ok(reply) => {
                decision["answers"] = json!(reply.answers);
                decision["backend"] = json!(model);
                if let Some(cost) = reply.cost_usd {
                    decision["costUsd"] = number(cost);
                }
                decision["model"] = json!(reply.model);
                if let Some(tokens) = reply.input_tokens {
                    decision["inputTokens"] = number(tokens);
                }
            }
            Err(why) => {
                decision["backend"] = json!("rules-fallback");
                decision["fallbackReason"] = json!(why);
            }
        }
    }
    let latency = crate::shared::state::now_ms() - started;
    decision["at"] = json!(crate::shared::state::iso(started));
    decision["latencyMs"] = json!(latency);
    Some(decision)
}

/// The decision receipt faro.ts `decide` keeps: what was asked (redacted) in its inputs, the
/// model that answered in its outputs, the list price as its cost.
pub(crate) fn keep(
    call: &Call,
    config: Option<&Value>,
    scope: &Scope,
    rationale: Option<&str>,
    state: &Value,
    raw: Option<&Value>,
    decision: &Value,
) -> Option<(Value, Option<String>)> {
    let home = std::env::var("HOME").ok()?;
    let secrets = crate::decisions::guardrail::secrets(config)?;
    // redactPayload's default: each string past 200 characters cut.
    let redact = |v: &Value| crate::shared::text::redact::payload(v, &home, &secrets, Some(200));
    let mut inputs = Map::new();
    inputs.insert("state".into(), redact(state));
    inputs.insert("questions".into(), redact(raw?));
    if let Some(r) = rationale.filter(|r| !r.is_empty()) {
        inputs.insert("rationale".into(), redact(&json!(r)));
    }
    let mut outputs = json!({"latencyMs": decision["latencyMs"]});
    if let Some(m) = decision.get("model") {
        outputs["model"] = m.clone();
    }
    if let Some(f) = decision.get("fallbackReason") {
        outputs["fallbackReason"] = redact(f);
    }
    let n = decision["answers"].as_array()?.len();
    let summary = format!(
        "Faro answered {n} question{} ({})",
        if n == 1 { "" } else { "s" },
        decision["backend"].as_str()?
    );
    let id = |r: &Option<Map<String, Value>>| {
        r.as_ref().and_then(|r| r["id"].as_str()).map(str::to_owned)
    };
    let agent = scope
        .session
        .as_ref()
        .and_then(|s| s["agent"].as_str())
        .filter(|a| *a != "terminal")
        .map(str::to_owned);
    let words = |t: &str| crate::shared::text::redact::whole(t, &home, &secrets);
    let action = crate::receipts::write::Action {
        kind_type: "decision",
        kind: "decision",
        summary,
        project: scope.project.clone(),
        session: id(&scope.session),
        agent,
        actor: id(&scope.actor),
        decisions: crate::receipts::decision_entries::decision_entries_with(decision, &words),
        inputs: Value::Object(inputs),
        outputs,
        cost: decision.get("costUsd").cloned(),
        ..Default::default()
    };
    let vault = crate::receipts::write::vault_of(config)?;
    let profile = crate::profile::context::current(call);
    Some(crate::receipts::write::kept(
        vault,
        &profile,
        &crate::cli::dispatch::argv()?,
        action,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_as_zod_reads_them() {
        let msg = |v: Value| questions(Some(&v)).err().unwrap_or_default();
        assert_eq!(
            questions(None).err().unwrap_or_default(),
            "invalid questions: (root): Invalid input: expected array, received undefined"
        );
        assert_eq!(
            msg(json!([{"kind": "X"}])),
            format!("invalid questions: 0.kind: {KINDS}")
        );
        assert_eq!(
            msg(json!([{"kind": "Choice", "id": "a", "options": ["x", "x"]}])),
            "invalid questions: 0.options: options must differ"
        );
        assert_eq!(
            msg(json!([{"kind": "Noul", "id": "a", "statement": "s", "x": 1, "y": 2}])),
            "invalid questions: 0: Unrecognized keys: \"x\", \"y\""
        );
        let ok = questions(Some(
            &json!([{"statement": "s", "id": "a", "kind": "Noul"}]),
        ))
        .unwrap_or_default();
        assert_eq!(
            crate::shared::formats::js_json::compact(&ok[0]),
            r#"{"kind":"Noul","id":"a","statement":"s"}"#
        );
        let even = even(&json!({"kind": "Score", "id": "s", "levels": ["a", "b", "c"]}));
        assert_eq!(even["answer"], 0.5);
    }
}
