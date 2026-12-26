//! Ask (logs) (logs/cloud-service.ts `ask` and `query`, ask.ts, range-read.ts, range-summary.ts,
//! ask-history.ts `keepTurn`, ask-stream.ts `claimStream`): a question about Cloud Logs entries, or a
//! sentence to turn into a query, answered by a headless `cloud-logs` run in General (sessions/run/skill.rs).

pub mod kept;

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, fail_held, say_data, usage_error};
use crate::git::recipes::data_fence;
use crate::logs::cloud::agent::{mask_entry, mask_text};
use crate::logs::cloud::errors::groups::folded_message;
use crate::logs::cloud::query as q;
use crate::logs::cloud::query::Query;
use crate::shared::formats::js_json::{held_lossy, held_text, text_of};
use crate::shared::formats::schema::js_trim;
use crate::vault::map::clip;

const SKILL: &str = "cloud-logs";
/// An entry's first line past this many characters is cut for the model (`MESSAGE_LIMIT`).
const MESSAGE_LIMIT: usize = 1000;
/// The most text a run reads about the logs (`LOGS_LIMIT_BYTES`).
const LOGS_LIMIT_BYTES: f64 = 60_000.0;
const TURNS_KEPT: usize = 6;
/// How many conversations are kept (ask-history.ts `KEPT`).
const KEPT: usize = 20;
/// range-summary.ts `LISTED`, `SAMPLES`, `TITLE_LIMIT`, `SAMPLE_HEAD`.
const LISTED: usize = 20;
const SAMPLES: usize = 3;
const TITLE_LIMIT: usize = 300;
const SAMPLE_HEAD: usize = 1000;

type Record = Map<String, Value>;

/// The GitTextRunner: a General `cloud-logs` run given `input`, its outcome or its refusal said.
fn run(
    call: &Call,
    config: Value,
    input: String,
    code: Option<(String, String)>,
    agent: &str,
    model: Option<&str>,
    on_start: &dyn Fn(&str) -> Option<()>,
) -> Option<Result<Record, ExitCode>> {
    let input = crate::sessions::run::skill::RunInput {
        skill: SKILL,
        project: Some(crate::sessions::start::launch::GENERAL),
        session: None,
        agent: Some(agent),
        args: &[],
        input: Some(input),
        code,
        model,
        flags: false,
        detached: false,
        yes: false,
        automation: None,
    };
    let done = crate::sessions::run::skill::run_text(call, config, &input, on_start)?;
    Some(done.map_err(|failure| failure.answer(call.json)))
}

/// answer.ts `answerParts`: an answer's suggested query, from its `query` fence; none when empty.
fn answer_query(answer: &str) -> Option<String> {
    const OPEN: &str = "```query\n";
    let start = answer.find(OPEN)?;
    let from = start + OPEN.len() - 1;
    let end = from + answer[from..].find("\n```")?;
    let query = js_trim(&answer[start + OPEN.len()..end.max(start + OPEN.len())]);
    (!query.is_empty()).then(|| query.to_owned())
}

/// `logs query` past its checks (logs/cloud/gcp.rs): the entries read, then `queryFromWords`.
pub fn from_words(
    call: &Call,
    config: Value,
    gcp: &Value,
    query: &Query,
    agent: Option<&str>,
) -> Option<ExitCode> {
    let json = call.json;
    let read = match q::cloud_logs(gcp, query, crate::shared::state::now_ms()) {
        Ok(read) => read,
        Err(e) => return Some(q::fail(call, e)),
    };
    let mut fields: Vec<String> = Vec::new();
    for e in &read.entries {
        let keys = crate::shared::formats::js_json::object_order(
            e["fields"].as_object().cloned().unwrap_or_default(),
        );
        for k in keys.keys() {
            if !fields.contains(k) {
                fields.push(k.clone());
            }
        }
    }
    let sentence = js_trim(call.arg("sentence"));
    if sentence.is_empty() {
        return Some(usage_error(json, "say in words what to find"));
    }
    let shown = query
        .filter
        .as_deref()
        .filter(|f| !f.is_empty())
        .unwrap_or("(none)");
    let named = if fields.is_empty() {
        "(none)".to_owned()
    } else {
        fields.join(", ")
    };
    let input = [
        "Write a query: answer with one Cloud Logging query in a fence tagged query, and nothing else.",
        "",
        "What to find:",
        sentence,
        "",
        "The query shown now:",
        &data_fence("text", shown),
        "",
        "Context fields the entries carry (jsonPayload.<name>):",
        &data_fence("text", &named),
    ]
    .join("\n");
    let agent = general_agent(&config, agent);
    let done = match run(call, config, input, None, &agent, None, &|_| Some(()))? {
        Ok(done) => done,
        Err(code) => return Some(code),
    };
    let done = Value::Object(done);
    let mut info = crate::sessions::run::skill::run_info(done.as_object()?);
    info.insert("agent".into(), json!(agent));
    let output = text_of(&done["output"]).unwrap_or_default();
    let found = answer_query(&output);
    let problem = match &found {
        Some(query) => crate::logs::cloud::config::filter_problem(query),
        None => Some("is missing"),
    };
    match found {
        Some(query) if done["ok"] == true && problem.is_none() => Some(say_data(
            json,
            &json!({"query": held_text(&query), "run": info}),
            &held_lossy(&query),
        )),
        _ => {
            let why = problem
                .map(str::to_owned)
                .or_else(|| text_of(&done["reason"]))
                .unwrap_or("undefined".into());
            let message = format!(
                "the {SKILL} run {} gave no usable query: it {why}",
                done["session"].as_str().unwrap_or_default()
            );
            Some(fail_held(
                json,
                "internal",
                &message,
                Some(json!({"run": info})),
            ))
        }
    }
}

/// General has no project override. Use the same agent for the launch and its recorded turn.
fn general_agent(config: &Value, requested: Option<&str>) -> String {
    requested
        .unwrap_or_else(|| config["defaultAgent"].as_str().unwrap_or("claude"))
        .to_owned()
}

/// `logs ask` (cloud-service.ts `ask`).
pub fn ask(call: &Call) -> Option<ExitCode> {
    let agent = match crate::logs::cloud::agent::requested(call) {
        Ok(agent) => agent,
        Err(code) => return Some(code),
    };
    let json = call.json;
    let query = match q::from_call(call) {
        Ok(query) => query,
        Err(code) => return Some(code),
    };
    let (config, gcp) = match crate::logs::cloud::gcp_config(call) {
        Ok(found) => found,
        Err(code) => return Some(code),
    };
    let env = match q::env_of(&gcp, query.env.as_deref()) {
        Ok(env) => env,
        Err(e) => return Some(q::fail(call, e)),
    };
    let logs = &config["logs"];
    let mask = logs["mask"] != json!(false);
    let agent = general_agent(&config, agent);
    let named = call.values.value("code");
    if agent != "claude"
        && named.is_some_and(|name| {
            !matches!(name, "general" | crate::sessions::start::launch::GENERAL)
        })
    {
        return Some(usage_error(
            json,
            "Only Claude can read project code during Ask. Use --agent claude or omit --code.",
        ));
    }
    let ask_model = logs["askModel"]
        .as_str()
        .filter(|_| agent == "claude")
        .map(str::to_owned);
    let mut read_query = query.clone();
    read_query.env = Some(env.clone().unwrap_or_else(|| q::ALL_ENVS.into()));
    let now = crate::shared::state::now_ms();
    let filters = match q::cloud_filters(&gcp, &read_query, now) {
        Ok(filters) => filters,
        Err(e) => return Some(q::fail(call, e)),
    };
    let caller = match crate::logs::cloud::agent::caller_read(call) {
        Ok(caller) => caller,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let allow = call.values.given("allow-prod") && !caller.in_window;
    let prod = crate::logs::cloud::agent::reads_prod(&gcp, env.as_deref());
    if let Err(code) =
        crate::logs::cloud::agent::prod_gate_allowing(call, &config, &filters, prod, allow)
    {
        return Some(code);
    }
    let runs = crate::profile::context::path_of(call, "runs");
    let stream = call.values.value("stream");
    if let Some(token) = stream {
        if let Err(refused) = crate::logs::cloud::ask::kept::token_refusal(call, token) {
            return Some(refused);
        }
        if Path::new(&format!("{runs}/{token}.ask")).exists() {
            let message = format!("stream token {token} is in use by another Ask");
            return Some(usage_error(json, &message));
        }
    }
    if named.is_some() && caller.in_window {
        let message = "Naming the code an Ask reads (--code) is a person's to do: from the app, or a terminal outside a Mesa session";
        return Some(usage_error(json, message));
    }
    let asks_file = crate::profile::context::path_of(call, "cloudAsks");
    let conversation = call.values.value("conversation");
    let earlier: Vec<Value> = crate::logs::cloud::ask::kept::read_asks(Path::new(&asks_file))
        .into_iter()
        .find(|a| conversation.is_some() && a["id"].as_str() == conversation)
        .and_then(|a| a["turns"].as_array().cloned())
        .unwrap_or_default();
    let read = match q::cloud_logs(&gcp, &read_query, now) {
        Ok(read) => read,
        Err(e) => return Some(q::fail(call, e)),
    };
    let mut range_query = read_query.clone();
    range_query.limit = None;
    let range = read_range(call, &gcp, &range_query, mask)?;
    let refs: Vec<String> = match query.services.as_ref().filter(|s| !s.is_empty()) {
        Some(services) => services.clone(),
        None => read
            .entries
            .iter()
            .map(|e| {
                format!(
                    "{}/{}",
                    e["project"].as_str().unwrap_or_default(),
                    e["service"].as_str().unwrap_or("-")
                )
            })
            .collect(),
    };
    let code = if agent == "claude" {
        code_project(&logs["fixProjects"], &refs, named)
    } else {
        None
    };
    let filter = read
        .filters
        .iter()
        .map(|(p, f)| {
            let f = f.as_str().unwrap_or_default();
            format!("{p}: {}", if mask { mask_text(f) } else { f.to_owned() })
        })
        .collect::<Vec<_>>()
        .join("\n");
    let entries: Vec<Value> = if mask {
        read.entries.iter().map(mask_entry).collect()
    } else {
        read.entries.clone()
    };
    let code_entry = match &code {
        None => None,
        Some(name) => {
            let registry = crate::projects::registry::registry(Path::new(
                &crate::profile::context::path_of(call, "registry"),
            ))?;
            match registry.into_iter().find(|e| e["name"] == name.as_str()) {
                Some(e) => Some((name.clone(), e["path"].as_str()?.to_owned())),
                None => {
                    let message = format!("no project named {name}; see mesa projects");
                    return Some(fail(json, "not_found", &message));
                }
            }
        }
    };
    let question = call.arg("question");
    if js_trim(question).is_empty() {
        return Some(usage_error(json, "ask a question about the logs"));
    }
    let input = ask_input(
        question,
        &filter,
        &entries,
        &range,
        code_entry.as_ref(),
        &earlier,
    );
    let token_file = stream.map(|t| format!("{runs}/{t}.ask"));
    let started = |session: &str| match &token_file {
        Some(file) => {
            crate::shared::state::write_atomic(Path::new(file), session.as_bytes(), 0o600)
        }
        None => Some(()),
    };
    let done = run(
        call,
        config.clone(),
        input,
        code_entry,
        &agent,
        ask_model.as_deref(),
        &started,
    );
    if let Some(file) = &token_file {
        let _ = std::fs::remove_file(file);
    }
    let done = match done? {
        Ok(done) => done,
        Err(code) => return Some(code),
    };
    let done = Value::Object(done);
    let session = done["session"].as_str().unwrap_or_default().to_owned();
    let mut info = crate::sessions::run::skill::run_info(done.as_object()?);
    info.insert("agent".into(), json!(agent));
    if let Some(model) = &ask_model {
        info.insert("model".into(), json!(model));
    }
    let output = text_of(&done["output"]).unwrap_or_default();
    let answer = js_trim(&output).to_owned();
    if done["ok"] != true || answer.is_empty() {
        let why = text_of(&done["reason"]).unwrap_or("its answer was empty".into());
        let message = format!("the {SKILL} run {session} gave no answer: {why}");
        return Some(fail_held(
            json,
            "internal",
            &message,
            Some(json!({"run": info})),
        ));
    }
    let cited = cited(&answer);
    let mut queries: Vec<Value> = read
        .filters
        .iter()
        .map(|(p, f)| json!({"project": p, "filter": f, "own": query.own()}))
        .collect();
    queries.extend(run_queries(&format!("{runs}/{session}.queries.jsonl")));
    let mut turn = json!({
        "at": crate::shared::state::now_iso(),
        "question": question,
        "query": turn_query(&query, env.as_deref()),
        "answer": held_text(&answer),
        "cited": cited,
        "queries": queries,
        "session": session,
        "agent": agent,
    });
    if let Some(code) = &code {
        turn["code"] = json!(code);
    }
    if let Some(model) = &ask_model {
        turn["model"] = json!(model);
    }
    turn["durationMs"] = done["durationMs"].clone();
    if let Some(cost) = done.get("costUsd").filter(|c| !c.is_null()) {
        turn["costUsd"] = cost.clone();
    }
    turn["entries"] = entries
        .iter()
        .filter(|e| cited.iter().any(|c| e["id"] == c.as_str()))
        .map(model_entry)
        .collect();
    let id = conversation.map_or_else(|| session.clone(), str::to_owned);
    let kept = keep_turn(Path::new(&asks_file), &id, turn)?;
    let shown: Vec<Value> = if crate::logs::cloud::agent::masks(&caller, &config) {
        read.entries.iter().map(mask_entry).collect()
    } else {
        read.entries
    };
    let mut data = json!({
        "conversation": kept,
        "projects": gcp["projects"],
        "env": env,
        "filters": read.filters,
        "entries": shown,
        "warnings": read.warnings,
        "answer": held_text(&answer),
        "cited": cited,
        "run": info,
        "queries": queries,
    });
    if let Some(code) = &code {
        data["code"] = json!(code);
    }
    Some(say_data(json, &data, &held_lossy(&answer)))
}

/// ask.ts `codeProject`: the project named (general for none), else the one most of `refs` map
/// to in logs.fixProjects, General left out, the first seen on a tie.
fn code_project(fix_projects: &Value, refs: &[String], named: Option<&str>) -> Option<String> {
    if let Some(named) = named {
        return (named != "general" && named != crate::sessions::start::launch::GENERAL)
            .then(|| named.to_owned());
    }
    let mut counts: Vec<(String, usize)> = Vec::new();
    for r in refs {
        let Some(project) = fix_projects.get(r).and_then(Value::as_str) else {
            continue;
        };
        if project.is_empty() || project == crate::sessions::start::launch::GENERAL {
            continue;
        }
        match counts.iter_mut().find(|(p, _)| p == project) {
            Some((_, n)) => *n += 1,
            None => counts.push((project.to_owned(), 1)),
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    counts.into_iter().next().map(|(p, _)| p)
}

/// The filters a turn was asked with (`{...kept, env}`), as queryOf gives them.
fn turn_query(query: &Query, env: Option<&str>) -> Value {
    let mut out = Map::new();
    let mut put = |k: &str, v: Option<Value>| {
        if let Some(v) = v {
            out.insert(k.into(), v);
        }
    };
    put(
        "env",
        env.map(|e| json!(e))
            .or_else(|| query.env.as_ref().map(|e| json!(e))),
    );
    put("services", query.services.as_ref().map(|v| json!(v)));
    put("trace", query.trace.as_ref().map(|v| json!(v)));
    put("fields", query.fields.clone().map(Value::Object));
    put("filter", query.filter.as_ref().map(|v| json!(v)));
    put("projects", query.projects.as_ref().map(|v| json!(v)));
    put("all", query.all.then(|| json!(true)));
    put("severity", query.severity.as_ref().map(|v| json!(v)));
    put("text", query.text.as_ref().map(|v| json!(v)));
    put("since", query.since.as_ref().map(|v| json!(v)));
    Value::Object(out)
}

/// The `[id]` citations of `answer` (`/\[([\w-]{4,})\]/g`), each once, in order.
fn cited(answer: &str) -> Vec<String> {
    let b = answer.as_bytes();
    let mut found: Vec<String> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'[' {
            let run = b[i + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_' || **c == b'-')
                .count();
            if run >= 4 && b.get(i + 1 + run) == Some(&b']') {
                let id = answer[i + 1..i + 1 + run].to_owned();
                if !found.contains(&id) {
                    found.push(id);
                }
                i += run + 2;
                continue;
            }
        }
        i += 1;
    }
    found
}

/// ask.ts `runQueries`: the queries the run kept, one JSON line each; a line that does not read is
/// left out.
fn run_queries(file: &str) -> Vec<Value> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    text.split('\n')
        .filter(|l| !l.is_empty())
        .filter_map(|l| crate::shared::formats::js_json::parse(l).flatten())
        .collect()
}

/// ask.ts `modelEntry`: its message's first line cut, its stack folded.
fn model_entry(entry: &Value) -> Value {
    let mut e = entry.clone();
    e["message"] = json!(folded_message(
        entry["message"].as_str().unwrap_or_default(),
        MESSAGE_LIMIT
    ));
    e
}

/// ask-history.ts `keepTurn`: `turn` added to conversation `id`, moved first, under the file's
/// lock, the oldest past KEPT gone; the conversation's id.
fn keep_turn(file: &Path, id: &str, turn: Value) -> Option<String> {
    if let Some(dir) = file.parent() {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .ok()?;
    }
    crate::shared::state::locked(file, || {
        let kept = crate::logs::cloud::ask::kept::read_asks(file);
        let mut turns: Vec<Value> = kept
            .iter()
            .find(|a| a["id"] == id)
            .and_then(|a| a["turns"].as_array().cloned())
            .unwrap_or_default();
        turns.push(turn);
        let mut next = vec![json!({"id": id, "turns": turns})];
        next.extend(kept.into_iter().filter(|a| a["id"] != id));
        next.truncate(KEPT);
        let valid = crate::shared::formats::schema::parse(
            &crate::logs::cloud::ask::kept::asks_schema(),
            Some(&Value::Array(next)),
        )??;
        let text = format!(
            "{}\n",
            crate::shared::formats::js_json::stringify(&valid, "  ")
        );
        let old = std::fs::read_to_string(file).ok();
        if old.as_deref() != Some(text.as_str()) {
            let mode = match &old {
                None => 0o600,
                Some(_) => {
                    std::os::unix::fs::PermissionsExt::mode(
                        &std::fs::metadata(file).ok()?.permissions(),
                    ) & 0o777
                }
            };
            crate::shared::state::write_atomic(file, text.as_bytes(), mode)?;
        }
        Some(id.to_owned())
    })?
}

/// range-read.ts `readRange`: the range's error groups (masked with `mask`), counts and deploys; one
/// that fails is a note, never the Ask's error.
fn read_range(call: &Call, gcp: &Value, query: &Query, mask: bool) -> Option<Value> {
    let failed = |e: crate::logs::cloud::gcloud::Error| json!({"failed": e.1});
    let errors = match crate::logs::cloud::errors::cloud_errors(
        gcp,
        query,
        crate::shared::state::now_ms(),
    ) {
        Ok(found) => {
            let found = if mask {
                crate::logs::cloud::errors::mask_errors(found)
            } else {
                found
            };
            json!({"groups": found["groups"]})
        }
        Err(e) => failed(e),
    };
    let volume = crate::logs::cloud::counts::volume::volume(gcp, query).unwrap_or_else(failed);
    let deploy_query = Query {
        env: query.env.clone(),
        projects: query.projects.clone(),
        services: query.services.clone(),
        since: query.since.clone(),
        ..Query::default()
    };
    let file = crate::profile::context::path_of(call, "cloudDeploys");
    let deploys = crate::logs::cloud::deploys::cached(Path::new(&file), &deploy_query, || {
        crate::logs::cloud::deploys::read(gcp, &deploy_query)
    })
    .unwrap_or_else(failed);
    let since = query.since.clone().unwrap_or_else(|| "1h".into());
    Some(json!({"since": since, "errors": errors, "volume": volume, "deploys": deploys}))
}

/// As many of `lines` as `budget` bytes hold, in order, and the bytes they take (`fitting`).
fn fitting(lines: Vec<String>, budget: f64) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut bytes = 0;
    for line in lines {
        let next = bytes + line.len() + 1;
        if next as f64 > budget {
            break;
        }
        bytes = next;
        out.push(line);
    }
    (out, bytes)
}

fn num(v: &Value) -> String {
    cli_help::js::number_to_string(v.as_f64().unwrap_or(f64::NAN))
}

/// range-summary.ts `rangeSummary`, cut by lines to `max_bytes`.
fn range_summary(facts: &Value, max_bytes: f64) -> String {
    let shown = |count: usize, total: usize| {
        if count < total {
            format!("{count} of {total}")
        } else {
            total.to_string()
        }
    };
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut lines = vec![
        format!(
            "Over the whole range (since {}), not only the entries below:",
            text(&facts["since"])
        ),
        String::new(),
    ];
    let errors = &facts["errors"];
    if errors.get("failed").is_some() {
        lines.push(format!(
            "Error groups: not read ({}).",
            text(&errors["failed"])
        ));
    } else {
        let groups = errors["groups"].as_array().cloned().unwrap_or_default();
        lines.push(format!(
            "Error groups ({}), biggest first:",
            shown(LISTED.min(groups.len()), groups.len())
        ));
        for g in groups.iter().take(LISTED) {
            let badge = match g["badge"].as_str() {
                Some("new") => " New,",
                Some("back") => " Back again,",
                _ => "",
            };
            let services: Vec<String> = g["services"]
                .as_array()
                .into_iter()
                .flatten()
                .map(text)
                .collect();
            let services = if services.is_empty() {
                "no service".to_owned()
            } else {
                services.join(", ")
            };
            lines.push(format!(
                "- x{} in {} ({services}),{badge} first {}, last {}: {} (group {})",
                num(&g["count"]),
                text(&g["project"]),
                text(&g["firstSeen"]),
                text(&g["lastSeen"]),
                clip(&text(&g["message"]), TITLE_LIMIT),
                clip(&text(&g["id"]), 80)
            ));
        }
        if groups.is_empty() {
            lines.push("- none".into());
        }
    }
    lines.push(String::new());
    let volume = &facts["volume"];
    let severities = |pairs: Vec<(String, String)>| {
        pairs
            .into_iter()
            .map(|(s, c)| format!("{s} {c}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    if volume.get("failed").is_some() {
        lines.push(format!(
            "Severity counts: not read ({}).",
            text(&volume["failed"])
        ));
    } else if volume["counted"] != true {
        lines.push(format!(
            "Severity counts: not counted ({}).",
            text(&volume["why"])
        ));
    } else {
        let mut totals: Vec<(String, String)> = Vec::new();
        for s in volume["severities"].as_array().into_iter().flatten() {
            let (name, count) = (text(&s["severity"]), num(&s["count"]));
            match totals.iter_mut().find(|(n, _)| *n == name) {
                Some(kept) => kept.1 = count,
                None => totals.push((name, count)),
            }
        }
        lines.push(format!(
            "Severity counts over the range, Cloud Monitoring: {}",
            severities(totals)
        ));
        let services = volume["services"].as_array().cloned().unwrap_or_default();
        if !services.is_empty() {
            lines.push(format!(
                "Per service ({}):",
                shown(LISTED.min(services.len()), services.len())
            ));
            for s in services.iter().take(LISTED) {
                let counts = s["severities"]
                    .as_object()
                    .cloned()
                    .map(crate::shared::formats::js_json::object_order)
                    .unwrap_or_default();
                let counts = counts.iter().map(|(k, v)| (k.clone(), num(v))).collect();
                lines.push(format!(
                    "- {}/{} ({}): {}",
                    text(&s["project"]),
                    text(&s["name"]),
                    text(&s["kind"]),
                    severities(counts)
                ));
            }
        }
    }
    lines.push(String::new());
    let deploys = &facts["deploys"];
    if deploys.get("failed").is_some() {
        lines.push(format!("Deploys: not read ({}).", text(&deploys["failed"])));
    } else {
        let mut list = deploys["deploys"].as_array().cloned().unwrap_or_default();
        // ISO times: localeCompare reads them in code unit order.
        list.sort_by(|a, b| text(&b["at"]).cmp(&text(&a["at"])));
        if list.is_empty() {
            lines.push("Deploys in the range: none found.".into());
        } else {
            lines.push(format!(
                "Deploys in the range ({}), newest first:",
                shown(LISTED.min(list.len()), list.len())
            ));
            for d in list.iter().take(LISTED) {
                lines.push(format!(
                    "- {} {}/{} revision {} ({})",
                    text(&d["at"]),
                    text(&d["project"]),
                    text(&d["service"]),
                    text(&d["revision"]),
                    text(&d["source"])
                ));
            }
        }
        for note in deploys["notes"].as_array().into_iter().flatten() {
            lines.push(format!(
                "Deploys not read from {}: {}",
                text(&note["project"]),
                text(&note["message"])
            ));
        }
    }
    let mut kept = Vec::new();
    let mut bytes = 0;
    for line in lines {
        bytes += line.len() + 1;
        if bytes as f64 > max_bytes {
            kept.push("... (the summary was cut here)".to_owned());
            break;
        }
        kept.push(line);
    }
    kept.join("\n")
}

/// range-summary.ts `groupSamples`: a few deduplicated samples of each group, as JSON lines.
fn group_samples(groups: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    for g in groups.iter().take(LISTED) {
        let samples: Vec<Value> = match g["samples"].as_array().filter(|s| !s.is_empty()) {
            Some(samples) => samples
                .iter()
                .map(|e| json!({"time": e["time"], "service": e["service"], "message": e["message"]}))
                .collect(),
            None => {
                let sample = g["sample"].as_str().filter(|s| !s.is_empty()).or(g["message"].as_str());
                vec![json!({"time": g["lastSeen"], "service": g["services"].get(0).cloned().unwrap_or(Value::Null), "message": sample})]
            }
        };
        let mut seen: Vec<String> = Vec::new();
        let group = clip(g["id"].as_str().unwrap_or_default(), 80);
        for s in samples {
            let message = s["message"].as_str().unwrap_or_default();
            let key =
                crate::logs::normalize::strict(message.split('\n').next().unwrap_or_default());
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            if seen.len() > SAMPLES {
                break;
            }
            let line = json!({"group": group, "time": s["time"], "service": s["service"], "message": folded_message(message, SAMPLE_HEAD)});
            out.push(crate::shared::formats::js_json::compact(&line));
        }
    }
    out
}

/// ask.ts `askInput`: the run's stdin, the logs fenced as data within LOGS_LIMIT_BYTES.
fn ask_input(
    question: &str,
    filter: &str,
    entries: &[Value],
    range: &Value,
    code: Option<&(String, String)>,
    earlier: &[Value],
) -> String {
    let summary = range_summary(range, LOGS_LIMIT_BYTES / 2.0);
    let all_samples = match range["errors"]["groups"].as_array() {
        Some(groups) if range["errors"].get("failed").is_none() => group_samples(groups),
        _ => Vec::new(),
    };
    let left = LOGS_LIMIT_BYTES - summary.len() as f64;
    let total_samples = all_samples.len();
    let (samples, sample_bytes) = fitting(all_samples, left * (1.0 / 3.0));
    let lines: Vec<String> = entries
        .iter()
        .map(|e| crate::shared::formats::js_json::compact(&model_entry(e)))
        .collect();
    let (page, _) = fitting(lines, left - sample_bytes as f64);
    let turns = &earlier[earlier.len().saturating_sub(TURNS_KEPT)..];
    let mut out: Vec<String> = Vec::new();
    if !turns.is_empty() {
        let talk: Vec<String> = turns
            .iter()
            .map(|t| {
                format!(
                    "Q: {}\nA: {}",
                    crate::shared::formats::js_json::lossy(&t["question"]).unwrap_or_default(),
                    crate::shared::formats::js_json::lossy(&t["answer"]).unwrap_or_default()
                )
            })
            .collect();
        out.extend([
            "The conversation so far, oldest first:".into(),
            data_fence("text", &talk.join("\n\n")),
            String::new(),
        ]);
    }
    out.extend([
        "Question:".into(),
        js_trim(question).to_owned(),
        String::new(),
    ]);
    if let Some((name, path)) = code {
        out.push(format!("The code of {name}, the project behind these services, is in {path}: read it there with Read, Grep and Glob (pass that folder as the path)."));
        out.push(String::new());
    }
    let or_none = |lines: &[String]| {
        if lines.is_empty() {
            "(none)".to_owned()
        } else {
            lines.join("\n")
        }
    };
    out.extend([
        "The range, summarised over its whole span:".into(),
        data_fence("text", &summary),
        String::new(),
        format!("A few samples of each error group, deduplicated, one JSON object a line ({} of {total_samples}):", samples.len()),
        data_fence("jsonl", &or_none(&samples)),
        String::new(),
        "The Cloud Logging filter the entries were read with, per GCP project:".into(),
        data_fence("text", filter),
        String::new(),
        format!("The entries, newest first, one JSON object a line ({} of {}):", page.len(), entries.len()),
        data_fence("jsonl", &or_none(&page)),
    ]);
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fuzz twin against core's answerParts, filterProblem and ask's trim and citations:
    /// `ANSWER_TWIN=<cases.jsonl>`, each `[JSON of the run's output, JSON of what node read]`.
    #[test]
    #[ignore]
    fn twin_against_core() {
        let path = std::env::var("ANSWER_TWIN").unwrap();
        let (mut ok, mut bad) = (0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (output, node): (String, String) = serde_json::from_str(line).unwrap();
            let output =
                text_of(&crate::shared::formats::js_json::parse_js(&output).unwrap()).unwrap();
            let answer = js_trim(&output).to_owned();
            let query = answer_query(&output);
            let problem = match &query {
                Some(q) => crate::logs::cloud::config::filter_problem(q),
                None => Some("is missing"),
            };
            let got = crate::shared::formats::js_json::compact(&json!({
                "answer": held_text(&answer),
                "cited": cited(&answer),
                "query": query.as_deref().map(held_text),
                "problem": problem,
                "shown": held_lossy(&answer),
                "shownQuery": held_lossy(query.as_deref().unwrap_or_default()),
            }));
            if got == node {
                ok += 1;
            } else {
                bad.push(format!("{output:?}: rust {got} node {node}"));
            }
        }
        eprintln!("{}", json!({"ok": ok, "bad": bad.len()}));
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(12)]);
    }

    #[test]
    fn citations_and_queries() {
        assert_eq!(
            cited("see [abcd] and [ab] [x_y-z] [abcd] [abcde"),
            ["abcd", "x_y-z"]
        );
        assert_eq!(
            answer_query("a\n```query\n severity>=ERROR \n```\nb").as_deref(),
            Some("severity>=ERROR")
        );
        assert_eq!(answer_query("```query\n\n```"), None);
    }
}
