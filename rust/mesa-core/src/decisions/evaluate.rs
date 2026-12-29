//! `mesa decisions evaluate` at the relevance (decisions/context.rs), next-step and evidence sites (cli decisions/evaluate.ts over
//! service.ts `evaluate`, request.ts, packet.ts, evaluate.ts and advice.ts): the request checked as
//! DecisionRequestSchema checks it, its packet built and asked of the Decision model through Faro
//! (decisions/decide.rs), the answer read against ACCEPT_AT, noted in the session's decisions file, and
//! worded as fixed advice; kept as a decision receipt only with --rationale.

use std::process::ExitCode;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, say_data, usage_error};
use crate::decisions::session_decisions::{EVALUATION, use_data, valid};
use crate::shared::formats::js_json::{number, to_fixed};
use crate::shared::state::Change;
use crate::vault::map::clip;

/// Issues as zod reports them: a path and a message.
type Issues = Vec<(String, String)>;

const SITES: &str = r#""relevance"|"next-step"|"evidence""#;
const FIELDS: &str = "Fields: site (relevance, next-step or evidence), query (relevance: what to find (default: the goal)), candidates (next-step: the steps to choose from), events (next-step: recent facts, the situation), attempts (next-step: tried), claim (evidence: the completion claim), evidence (evidence: what shows it)";
pub(crate) const NO_MODEL: &str = "no decision model: add a key with mesa decisions key set";
const PACKET_CHARS: usize = 4096;

fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn join(path: &str, more: &str) -> String {
    if path.is_empty() {
        more.to_owned()
    } else {
        format!("{path}.{more}")
    }
}

/// `z.string().max(max)` (a check zod runs on an array's length too).
fn text(issues: &mut Issues, path: &str, v: &Value, max: usize) {
    match v {
        Value::String(s) if len16(s) > max => issues.push((
            path.into(),
            format!("Too big: expected string to have <={max} characters"),
        )),
        Value::String(_) => {}
        other => {
            issues.push((
                path.into(),
                format!("Invalid input: expected string, received {}", kind(other)),
            ));
            if let Value::Array(a) = other
                && a.len() > max
            {
                issues.push((
                    path.into(),
                    format!("Too big: expected array to have <={max} items"),
                ));
            }
        }
    }
}

/// packet.ts STEP_ID: `^[a-z0-9][a-z0-9-]{0,39}$`.
fn step_id(id: &str) -> bool {
    let b = id.as_bytes();
    let ok = |c: &u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    !b.is_empty() && b.len() <= 40 && ok(&b[0]) && b[1..].iter().all(|c| ok(c) || *c == b'-')
}

fn unknown(issues: &mut Issues, path: &str, m: &Map<String, Value>, shape: &[&str]) {
    let keys: Vec<String> = crate::shared::formats::js_json::object_order(m.clone())
        .keys()
        .filter(|k| !shape.contains(&k.as_str()))
        .map(|k| format!("\"{k}\""))
        .collect();
    if !keys.is_empty() {
        let s = if keys.len() == 1 { "" } else { "s" };
        issues.push((
            path.into(),
            format!("Unrecognized key{s}: {}", keys.join(", ")),
        ));
    }
}

fn list(
    issues: &mut Issues,
    path: &str,
    v: &Value,
    min: usize,
    max: usize,
    item: &dyn Fn(&mut Issues, &str, &Value),
) {
    let Value::Array(items) = v else {
        issues.push((
            path.into(),
            format!("Invalid input: expected array, received {}", kind(v)),
        ));
        return;
    };
    for (i, x) in items.iter().enumerate() {
        item(issues, &join(path, &i.to_string()), x);
    }
    if items.len() < min {
        issues.push((
            path.into(),
            format!("Too small: expected array to have >={min} items"),
        ));
    }
    if items.len() > max {
        issues.push((
            path.into(),
            format!("Too big: expected array to have <={max} items"),
        ));
    }
}

const SHAPE: [&str; 7] = [
    "site",
    "query",
    "candidates",
    "events",
    "attempts",
    "claim",
    "evidence",
];

/// request.ts `decisionRequest`: the request in its shape's order, or the usage message naming
/// every field it gets wrong (`misfit`) and the ones it takes.
fn request(raw: &Value, automatic: bool) -> Result<Map<String, Value>, String> {
    let mut issues: Issues = Vec::new();
    let Value::Object(raw) = raw else {
        let message = format!(
            "arguments: Invalid input: expected object, received {}",
            kind(raw)
        );
        return Err(format!("decision request: {message}. {FIELDS}"));
    };
    let site = raw.get("site").and_then(Value::as_str);
    if !site.is_some_and(|s| ["relevance", "next-step", "evidence"].contains(&s)) {
        issues.push((
            "site".into(),
            format!("Invalid option: expected one of {SITES}"),
        ));
    }
    if let Some(q) = raw.get("query") {
        // Match the original turn locally. Only the bounded packet leaves this process.
        text(
            &mut issues,
            "query",
            q,
            if automatic { PACKET_CHARS } else { 500 },
        );
    }
    if let Some(c) = raw.get("candidates") {
        list(&mut issues, "candidates", c, 1, 8, &|issues, path, x| {
            let Value::Object(m) = x else {
                issues.push((
                    path.into(),
                    format!("Invalid input: expected object, received {}", kind(x)),
                ));
                return;
            };
            match m.get("id") {
                Some(Value::String(id)) if step_id(id) => {}
                Some(Value::String(_)) => issues.push((
                    join(path, "id"),
                    "Invalid string: must match pattern /^[a-z0-9][a-z0-9-]{0,39}$/".into(),
                )),
                other => issues.push((
                    join(path, "id"),
                    format!(
                        "Invalid input: expected string, received {}",
                        other.map_or("undefined", kind)
                    ),
                )),
            }
            match m.get("step") {
                Some(s) => text(issues, &join(path, "step"), s, 300),
                None => issues.push((
                    join(path, "step"),
                    "Invalid input: expected string, received undefined".into(),
                )),
            }
            unknown(issues, path, m, &["id", "step"]);
        });
    }
    for field in ["events", "attempts"] {
        if let Some(v) = raw.get(field) {
            list(&mut issues, field, v, 0, 5, &|issues, path, x| {
                text(issues, path, x, 300)
            });
        }
    }
    if let Some(c) = raw.get("claim") {
        text(&mut issues, "claim", c, 500);
    }
    if let Some(e) = raw.get("evidence") {
        text(&mut issues, "evidence", e, PACKET_CHARS);
    }
    unknown(&mut issues, "", raw, &SHAPE);
    if !issues.is_empty() {
        let misfit: Vec<String> = issues
            .iter()
            .map(|(p, m)| format!("{}: {m}", if p.is_empty() { "arguments" } else { p }))
            .collect();
        return Err(format!("decision request: {}. {FIELDS}", misfit.join("; ")));
    }
    let mut out = Map::new();
    for k in SHAPE {
        if let Some(v) = raw.get(k) {
            let v = match (k, v) {
                ("candidates", Value::Array(c)) => Value::Array(
                    c.iter()
                        .map(|x| json!({"id": x["id"], "step": x["step"]}))
                        .collect(),
                ),
                _ => v.clone(),
            };
            out.insert(k.into(), v);
        }
    }
    Ok(out)
}

/// packet.ts `flat`: every run of whitespace one space, trimmed.
pub(crate) fn flat(text: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in text.chars() {
        if crate::shared::formats::schema::is_js_space(c) {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c);
        }
    }
    out
}

/// `fitted`: as many whole lines, in order, as fit in `room` after `head`.
pub(crate) fn fitted(head: usize, lines: &[String], room: f64) -> usize {
    let mut used = head as f64;
    let mut n = 0;
    for line in lines {
        let next = len16(line) as f64 + 1.0;
        if used + next > room {
            break;
        }
        used += next;
        n += 1;
    }
    n
}

/// `bullets`: the newest five items that fit, oldest first; `- none` for none.
fn bullets(items: &[Value], room: f64) -> String {
    let from = items.len().saturating_sub(5);
    let lines: Vec<String> = items[from..]
        .iter()
        .map(|i| format!("- {}", clip(&flat(i.as_str().unwrap_or_default()), 300)))
        .collect();
    let reversed: Vec<String> = lines.iter().rev().cloned().collect();
    let n = fitted(0, &reversed, room);
    let mut kept: Vec<String> = reversed[..n].to_vec();
    kept.reverse();
    if kept.is_empty() {
        "- none".into()
    } else {
        kept.join("\n")
    }
}

/// The packet (site, state, question) of a next-step or evidence request, or a usage message.
fn packet(
    session: &Map<String, Value>,
    r: &Map<String, Value>,
) -> Result<(String, String, Value), String> {
    if r["site"] == "evidence" {
        let (Some(claim), Some(evidence)) = (
            r.get("claim").and_then(Value::as_str),
            r.get("evidence").and_then(Value::as_str),
        ) else {
            return Err("evidence needs a claim and the evidence for it".into());
        };
        let trim = crate::shared::formats::schema::js_trim;
        if trim(claim).is_empty() || trim(evidence).is_empty() {
            return Err("evidence needs a claim and the evidence for it".into());
        }
        let head = format!("Claim: {}\nEvidence:\n", clip(&flat(claim), 300));
        let state = format!(
            "{head}{}",
            clip(trim(evidence), PACKET_CHARS - len16(&head))
        );
        let question = json!({"kind": "Noul", "id": "supported", "statement": "The evidence supports the completion claim"});
        return Ok(("evidence".into(), state, question));
    }
    let Some(candidates) = r.get("candidates").and_then(Value::as_array) else {
        return Err("next-step needs candidates".into());
    };
    let ids: Vec<&str> = candidates.iter().filter_map(|c| c["id"].as_str()).collect();
    if let Some(bad) = ids.iter().find(|id| !step_id(id) || **id == "defer") {
        return Err(format!(
            "candidate id {} is not a short slug",
            crate::shared::formats::js_json::compact(&json!(bad))
        ));
    }
    if ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id)) {
        return Err("candidate ids repeat".into());
    }
    let steps: Vec<String> = candidates
        .iter()
        .map(|c| {
            format!(
                "- {}: {}",
                c["id"].as_str().unwrap_or_default(),
                clip(&flat(c["step"].as_str().unwrap_or_default()), 300)
            )
        })
        .collect();
    let goal = session
        .get("goal")
        .and_then(Value::as_str)
        .unwrap_or("none saved");
    let head = format!("Goal: {}\n", clip(&flat(goal), 300));
    let tail = format!("\nCandidates:\n{}", steps.join("\n"));
    let room = PACKET_CHARS as f64 - len16(&head) as f64 - len16(&tail) as f64 - 33.0;
    let none = Vec::new();
    let items = |k: &str| r.get(k).and_then(Value::as_array).unwrap_or(&none).clone();
    let state = format!(
        "{head}Recent events:\n{}\nAttempts so far:\n{}{tail}",
        bullets(&items("events"), room / 2.0),
        bullets(&items("attempts"), room / 2.0)
    );
    let mut options: Vec<Value> = ids.iter().map(|i| json!(i)).collect();
    options.push(json!("defer"));
    Ok((
        "next-step".into(),
        state,
        json!({"kind": "Choice", "id": "next", "options": options}),
    ))
}

/// The wording used to fit Jev 1.16's thresholds (archived sites.ts `siteQuestion`).
fn jev_wording(site: &str, question: &mut Value) {
    match site {
        "relevance" => {
            question["instructions"] =
                json!("Which candidate source is most relevant to the query?");
            question["criteria"] = json!({"none": "No candidate is relevant to the query."});
        }
        "next-step" => {
            question["instructions"] =
                json!("Which candidate step should the session take next toward its goal?");
            question["criteria"] = json!({"defer": "No candidate is clearly right: evidence is missing, every candidate repeats a failed attempt, or a human must decide."});
        }
        "evidence" => {
            question["criteria"] = json!({
                "true": "The evidence directly shows the claimed work is complete and verified.",
                "false": "The evidence is missing, unrelated, stale, contradictory or only asserts success.",
            });
        }
        _ => {}
    }
}

/// sites.ts `margin`: how decisively an answer leans, 0 to 1.
pub(crate) fn margin(answer: &Value) -> f64 {
    let ps: Vec<f64> = match &answer["probabilities"] {
        Value::Number(p) => {
            let p = p.as_f64().unwrap_or(0.0);
            vec![p, 1.0 - p]
        }
        Value::Object(m) => crate::shared::formats::js_json::object_order(m.clone())
            .values()
            .filter_map(Value::as_f64)
            .collect(),
        _ => Vec::new(),
    };
    let n = ps.len() as f64;
    if ps.len() < 2 {
        return 1.0;
    }
    let top = ps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    ((n * top - 1.0) / (n - 1.0)).clamp(0.0, 1.0)
}

/// An evaluation in EvaluationSchema's order, as a ready answer is kept.
fn ordered(e: &Value) -> Value {
    let mut out = Map::new();
    for k in EVALUATION {
        if let Some(v) = e.get(k) {
            out.insert(k.into(), crate::shared::formats::js_json::normalize(v));
        }
    }
    Value::Object(out)
}

/// The session decisions file changed by `f`, written in SessionDecisionsSchema's order.
pub(crate) fn change(dir: &str, id: &str, f: impl FnOnce(&mut Map<String, Value>)) -> Option<()> {
    let file = std::path::PathBuf::from(format!("{dir}/{id}.json"));
    crate::shared::state::change_json::<(), ()>(&file, |now| {
        let mut state = match now {
            None => json!({"use": [], "ready": []}),
            Some(v) if valid(v) => v.clone(),
            Some(_) => return Change::Original,
        };
        let Some(m) = state.as_object_mut() else { return Change::Original };
        f(m);
        let mut out = Map::new();
        if m.get("off") == Some(&Value::Bool(true)) {
            out.insert("off".into(), json!(true));
        }
        if let Some(Value::Object(seen)) = m.get("seen") {
            let mut s = Map::new();
            for k in ["tool", "advice"] {
                if let Some(v) = seen.get(k) {
                    s.insert(k.into(), v.clone());
                }
            }
            out.insert("seen".into(), Value::Object(s));
        }
        let uses: Vec<Value> = m["use"].as_array().into_iter().flatten().map(use_data).collect();
        out.insert("use".into(), Value::Array(uses));
        let ready: Vec<Value> = m["ready"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| json!({"key": r["key"], "at": r["at"], "evaluation": ordered(&r["evaluation"])}))
            .collect();
        out.insert("ready".into(), Value::Array(ready));
        Change::Next(Value::Object(out), ())
    })?
    .ok()
}

/// session-decisions.ts `useOf`.
fn use_of(e: &Value, at: &str) -> Value {
    let cached = e.get("cached").is_some();
    let mut u = json!({"at": at, "site": e["site"], "mode": e["mode"], "status": e["status"]});
    for k in [
        "model",
        "margin",
        "latencyMs",
        "inputTokens",
        "costUsd",
        "cached",
        "reason",
    ] {
        let skip = cached && (k == "inputTokens" || k == "costUsd");
        if let Some(v) = e.get(k).filter(|_| !skip) {
            u[k] = v.clone();
        }
    }
    u
}

/// advice.ts `adviceText`; at relevance `shared` are the words the picked source shares with the
/// query, named as the reason.
fn advice(e: &Value, shared: &[String]) -> String {
    let status = e["status"].as_str().unwrap_or_default();
    if status == "unavailable" {
        return format!(
            "No advice: {}.",
            e["reason"].as_str().unwrap_or("no answer")
        );
    }
    let model = e
        .get("model")
        .and_then(Value::as_str)
        .map_or(String::new(), |m| format!(", {m}"));
    let how = format!(
        " (margin {}{model})",
        to_fixed(e["margin"].as_f64().unwrap_or(0.0), 2)
    );
    if e["site"] == "relevance" {
        let answer = e["answer"].as_str().unwrap_or_default();
        // `because`: up to three shared words, quoted.
        let because = if shared.is_empty() {
            String::new()
        } else {
            let words: Vec<String> = shared.iter().take(3).map(|w| format!("\"{w}\"")).collect();
            format!(", because it shares {} with the query", words.join(", "))
        };
        return match status {
            "abstained" => format!(
                "Mesa is not sure which source is relevant, so they stay in their original order{how}."
            ),
            _ if answer == "none" => format!("No vault source is relevant to the query{how}."),
            // The hook adds the full citation beside the passage, once.
            _ if e["mode"] == "automatic" => {
                format!("Recommended{how}{because}. Read it before relying on it.")
            }
            _ => format!("Most relevant: {answer}{how}{because}. Read it before relying on it."),
        };
    }
    let evidence = e["site"] == "evidence";
    if status == "abstained" {
        return if evidence {
            format!(
                "Mesa is not sure whether the evidence supports the claim, so it gives no advice{how}."
            )
        } else {
            format!("Mesa is not sure of a next step, so it gives no advice{how}.")
        };
    }
    match (&e["answer"], evidence) {
        (Value::Bool(true), true) => format!(
            "The evidence supports the claim{how}. Advice only: it does not mark the work complete."
        ),
        (_, true) => format!(
            "The evidence does not support the claim{how}. Verify the work before calling it done."
        ),
        (a, false) if a == "defer" => format!(
            "Mesa defers{how}: no candidate is clearly right; get more evidence or ask a person."
        ),
        (a, false) => format!(
            "Suggested next step: {}{how}. Advice only: weigh it and act yourself.",
            a.as_str().unwrap_or_default()
        ),
    }
}

/// How an evaluation ended: its data and text, a refusal (code, message), or an answer printed.
pub enum Done {
    Answer(Value, String),
    Refused(&'static str, String),
    Printed(ExitCode),
}

/// `mesa decisions evaluate` of a JSON object read from stdin; `None` for the original.
pub fn answer(call: &Call, raw: &Map<String, Value>) -> Option<ExitCode> {
    let json = call.json;
    let given = call.values.value("session").filter(|s| !s.is_empty());
    let session = match crate::decisions::scope::binding(call, given)? {
        Ok(s) => s,
        Err(why) => return Some(usage_error(json, &why)),
    };
    let rationale = call.values.value("rationale");
    Some(
        match evaluate(
            call,
            &session,
            &Value::Object(raw.clone()),
            given.is_none(),
            rationale,
        )? {
            Done::Answer(data, text) => say_data(json, &data, &text),
            Done::Refused(code, message) => fail(json, code, &message),
            Done::Printed(code) => code,
        },
    )
}

/// How a request is asked (evaluate.ts `AssistMode` and its options): `automatic` beside a turn,
/// only at a site the model runs automatically; the model given `seconds`.
pub struct How {
    pub automatic: bool,
    pub seconds: u64,
}

/// On demand, from a tool or a command, within ON_DEMAND_MS.
pub const ON_DEMAND: How = How {
    automatic: false,
    seconds: crate::decisions::decide::DEADLINE_S,
};

/// service.ts `answer` of an on-demand request for `session`, then `saw('tool')` when
/// `saw_tool` and a model is chosen; `None` when the config or vault does not read.
pub fn evaluate(
    call: &Call,
    session: &Map<String, Value>,
    raw: &Value,
    saw_tool: bool,
    rationale: Option<&str>,
) -> Option<Done> {
    evaluate_with(call, session, raw, saw_tool, rationale, &ON_DEMAND)
}

/// `evaluate` asked as `how` says.
pub fn evaluate_with(
    call: &Call,
    session: &Map<String, Value>,
    raw: &Value,
    saw_tool: bool,
    rationale: Option<&str>,
    how: &How,
) -> Option<Done> {
    let deadline = how
        .automatic
        .then(|| std::time::Instant::now() + std::time::Duration::from_secs(how.seconds));
    let mode = if how.automatic {
        "automatic"
    } else {
        "on-demand"
    };
    let id = session["id"].as_str()?.to_owned();
    let request = match request(raw, how.automatic) {
        Ok(r) => r,
        Err(message) => return Some(Done::Refused("usage", message)),
    };
    let (model, opted) = crate::decisions::status::model_of(call)?;
    let dir = crate::profile::context::path_of(call, "decisions");
    let state = if model == "none" {
        None
    } else {
        match crate::decisions::session_decisions::read(&dir, &id)? {
            Ok(s) => Some(s),
            Err(message) => return Some(Done::Refused("invalid_config", message)),
        }
    };
    let disabled = state
        .as_ref()
        .is_some_and(|s| s.get("off") == Some(&Value::Bool(true)));
    // The relevance site's query, the project hub and the sources sent (context.ts scopedContext).
    let mut source_vault = None;
    let mut scoped: Option<(
        String,
        Option<Value>,
        Vec<crate::decisions::context::Source>,
    )> = None;
    let (site, text, mut question, revision) = if request["site"] == "relevance" {
        let query = request
            .get("query")
            .and_then(Value::as_str)
            .map(crate::shared::formats::schema::js_trim)
            .filter(|q| !q.is_empty());
        let goal = session
            .get("goal")
            .and_then(Value::as_str)
            .map(crate::sessions::start::open::without_brief)
            .map(crate::shared::formats::schema::js_trim)
            .filter(|g| !g.is_empty());
        // Preview the saved goal with the same filter as prepare and the prompt hook.
        let require_overlap = how.automatic || query.is_none();
        let Some(query) = query.or(goal).map(str::to_owned) else {
            return Some(Done::Refused(
                "usage",
                "relevance needs a query: the session saved no goal".into(),
            ));
        };
        // vaultOf; read without a word printed, as the MCP server's stdout is JSON-RPC.
        let file = crate::profile::context::path_of(call, "config");
        let config = crate::profile::config::load(std::path::Path::new(&file))??;
        let vault = config["vault"].as_str()?;
        let found = match crate::decisions::context::sources_of(
            call,
            vault,
            session,
            &query,
            require_overlap,
            deadline,
        )? {
            Ok(found) => found,
            Err(failed) => return Some(Done::Refused(failed.code, failed.message)),
        };
        let (text, question, sent) = crate::decisions::context::packet(&query, &found.sources);
        #[cfg(debug_assertions)]
        if call.name == "hook" && std::env::var_os("MESA_TEST_RECALL").is_some() {
            eprintln!(
                "recall {} {}",
                len16(&text),
                crate::shared::hash::sha256(text.as_bytes())
            );
        }
        source_vault = Some(vault.to_owned());
        scoped = Some((query, found.hub, sent));
        ("relevance".to_owned(), text, question, found.revision)
    } else {
        match packet(session, &request) {
            Ok((site, text, question)) => (site, text, question, String::new()),
            Err(message) => return Some(Done::Refused("usage", message)),
        }
    };
    let mut receipt: Option<(Value, Option<String>)> = None;
    let evaluation = if scoped.as_ref().is_some_and(|s| s.2.is_empty()) {
        // With no source there is nothing to ask.
        json!({"site": site, "mode": mode, "status": "unavailable", "reason": "no eligible vault source matched this query", "latencyMs": 0})
    } else if disabled {
        json!({"site": site, "mode": mode, "status": "unavailable", "reason": format!("decision assistance is off for session {id}"), "latencyMs": 0})
    } else if model == "none" {
        json!({"site": site, "mode": mode, "status": "unavailable", "reason": NO_MODEL, "latencyMs": 0})
    } else if how.automatic
        && crate::decisions::status::site_mode(&model, &site, opted).0 != "automatic"
    {
        let reason = format!("{model} is not proven for automatic {site} advice");
        json!({"site": site, "mode": mode, "status": "unavailable", "reason": reason, "latencyMs": 0})
    } else {
        // An automatic call where the model is not proven runs only on the person's opt-in.
        let experimental =
            how.automatic && crate::decisions::status::site_mode(&model, &site, opted).1;
        let accept_at = crate::decisions::status::accept_at(&model, &site);
        if model == "jev" {
            jev_wording(&site, &mut question);
        }
        let model_id = crate::decisions::systemone::model_id(&model);
        let keyed = json!([site, model_id, number(accept_at), revision, text, question]);
        let key: String =
            Sha256::digest(crate::shared::formats::js_json::compact(&keyed).as_bytes())
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
        let ready = state
            .as_ref()
            .and_then(|s| s["ready"].as_array())
            .and_then(|r| r.iter().find(|x| x["key"] == key.as_str()))
            .filter(|_| rationale.is_none())
            .map(|r| r["evaluation"].clone());
        let mut made = match ready {
            Some(mut e) => {
                e.as_object_mut()?.remove("experimental");
                e["mode"] = json!(mode);
                e["latencyMs"] = json!(0);
                e["cached"] = json!(true);
                e
            }
            None => {
                let file = crate::profile::context::path_of(call, "config");
                let config = crate::profile::config::load(std::path::Path::new(&file))?;
                let state_text = json!(text);
                let questions = [question.clone()];
                let decision = match rationale {
                    None => crate::decisions::decide::ask_unruled(
                        call,
                        config.as_ref(),
                        &state_text,
                        &questions,
                        match deadline {
                            Some(end) => end
                                .checked_duration_since(std::time::Instant::now())?
                                .as_secs_f64()
                                .ceil() as u64,
                            None => how.seconds,
                        },
                    )?,
                    Some(r) => {
                        let scope = match crate::decisions::decide::scope(call, None, Some(&id))? {
                            Ok(s) => s,
                            Err(code) => return Some(Done::Printed(code)),
                        };
                        let decision = crate::decisions::decide::ask_unruled(
                            call,
                            config.as_ref(),
                            &state_text,
                            &questions,
                            crate::decisions::decide::DEADLINE_S,
                        )?;
                        let asked = json!([question]);
                        let r = crate::shared::formats::schema::js_trim(r);
                        receipt = Some(crate::decisions::decide::keep(
                            call,
                            config.as_ref(),
                            &scope,
                            Some(r),
                            &state_text,
                            Some(&asked),
                            &decision,
                        )?);
                        decision
                    }
                };
                let latency = decision["latencyMs"].clone();
                let answer = &decision["answers"][0];
                if decision["backend"] != model.as_str() || answer.is_null() {
                    let why = decision["fallbackReason"]
                        .as_str()
                        .map_or(format!("{model} did not answer"), str::to_owned);
                    json!({"site": site, "mode": mode, "status": "unavailable", "reason": why, "latencyMs": latency})
                } else {
                    let m = margin(answer);
                    let mut e = json!({
                        "site": site, "mode": mode,
                        "status": if m >= accept_at { "accepted" } else { "abstained" },
                        "answer": answer["answer"], "probabilities": answer["probabilities"],
                        "margin": number(m), "acceptAt": number(accept_at),
                    });
                    if let Some(v) = decision.get("model") {
                        e["model"] = v.clone();
                    }
                    if let Some(v) = decision.get("inputTokens") {
                        e["inputTokens"] = v.clone();
                    }
                    e["latencyMs"] = latency;
                    if let Some(v) = decision.get("costUsd") {
                        e["costUsd"] = v.clone();
                    }
                    e
                }
            }
        };
        if experimental {
            made["experimental"] = json!(true);
        }
        // memory.note: every use kept, a fresh answer that came kept as ready too.
        let at = crate::shared::state::now_iso();
        let keep = made["status"] != "unavailable" && made.get("cached").is_none();
        let noted = made.clone();
        change(&dir, &id, |m| {
            let mut uses = m["use"].as_array().cloned().unwrap_or_default();
            uses.push(use_of(&noted, &at));
            let from = uses.len().saturating_sub(20);
            m.insert("use".into(), Value::Array(uses[from..].to_vec()));
            if keep {
                let mut ready: Vec<Value> = m["ready"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|r| r["key"] != key.as_str())
                    .cloned()
                    .collect();
                ready.push(json!({"key": key, "at": at, "evaluation": noted}));
                let from = ready.len().saturating_sub(16);
                m.insert("ready".into(), Value::Array(ready[from..].to_vec()));
            }
        })?;
        made
    };
    if saw_tool && model != "none" {
        saw(&dir, &id, "tool")?;
    }
    // At relevance the picked source's words shared with the query are the advice's reason.
    let shared = scoped
        .as_ref()
        .and_then(|(_, _, sent)| sent.iter().find(|s| evaluation["answer"] == s.id.as_str()));
    if call.name == "hook"
        && evaluation["status"] == "accepted"
        && let Some(source) = shared
    {
        let file = crate::profile::context::path_of(call, "config");
        let config = crate::profile::config::load(std::path::Path::new(&file))??;
        let vault = config["vault"].as_str()?;
        if Some(vault) != source_vault.as_deref() || !source.current(vault)? {
            return None;
        }
    }
    let words = advice(&evaluation, shared.map_or(&[], |s| &s.shared));
    let mut how: Vec<String> = vec![evaluation["status"].as_str().unwrap_or_default().to_owned()];
    if let Some(m) = evaluation
        .get("model")
        .and_then(Value::as_str)
        .filter(|m| !m.is_empty())
    {
        how.push(m.to_owned());
    }
    if let Some(m) = evaluation.get("margin").and_then(Value::as_f64) {
        how.push(format!("margin {}", to_fixed(m, 2)));
    }
    if evaluation.get("cached").is_some() {
        how.push("ready answer".into());
    }
    let (mut data, mut lines) = match scoped {
        Some((query, hub, sent)) => {
            let (mut context, sources) =
                crate::decisions::context::context(session, &query, hub, &sent, &evaluation);
            context.insert("evaluation".into(), evaluation);
            context.insert("advice".into(), json!(words));
            let lines = std::iter::once(words)
                .chain(sources)
                .chain([how.join(", ")]);
            (Value::Object(context), lines.collect())
        }
        None => (
            json!({"session": id, "site": site, "evaluation": evaluation, "advice": words}),
            vec![words, how.join(", ")],
        ),
    };
    if let Some((r, _)) = receipt {
        if let Some(path) = r["path"].as_str() {
            lines.push(format!("receipt {path}"));
        }
        data["receipt"] = r;
    }
    Some(Done::Answer(data, lines.join("\n")))
}

/// session-decisions.ts `saw(kind)`: the session's agent asked for advice now (`tool`), or was
/// sent some (`advice`).
pub fn saw(dir: &str, id: &str, kind: &str) -> Option<()> {
    let at = crate::shared::state::now_iso();
    change(dir, id, |m| {
        let mut seen = m
            .get("seen")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        seen.insert(kind.into(), json!(at));
        m.insert("seen".into(), Value::Object(seen));
    })
}
