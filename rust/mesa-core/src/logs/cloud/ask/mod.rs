//! Ask (logs) (logs/cloud-service.ts `ask` and `query`, ask.ts, ask-stream.ts `claimStream`): a question about Cloud Logs entries, or a
//! sentence to turn into a query, answered by a headless `cloud-logs` run in General (sessions/run/skill.rs).

mod entries;
mod focus;
mod input;
pub mod kept;
mod range;
mod summary;

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{fail, fail_held, say_data, usage_error};
use crate::git::recipes::data_fence;
use crate::logs::cloud::agent::{mask_entry, mask_text};
use crate::logs::cloud::ask::focus::{About, Found, without_detail};
use crate::logs::cloud::ask::input::{ask_input, model_entry};
use crate::logs::cloud::query as q;
use crate::logs::cloud::query::Query;
use crate::shared::formats::js_json::{held_lossy, held_text, text_of};
use crate::shared::formats::schema::js_trim;

const SKILL: &str = "cloud-logs";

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
    let agent = match crate::agents::command::requested(call) {
        Ok(agent) => agent,
        Err(failure) => return Some(failure.answer(call.json)),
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
    let about = match About::from_call(call, mask) {
        Ok(about) => about,
        Err(code) => return Some(code),
    };
    let read_query = about.narrow(Query {
        env: Some(env.clone().unwrap_or_else(|| q::ALL_ENVS.into())),
        ..query.clone()
    });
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
    // `narrow` may leave out the services picked, whose names say prod too.
    let mut services = query.services.iter().flatten();
    let prod = crate::logs::cloud::agent::reads_prod(&gcp, env.as_deref())
        || services.any(|service| crate::logs::cloud::agent::prod_word(service));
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
    let Found {
        asked,
        read,
        refs,
        own,
        focus,
        range,
    } = match about.read(call, &gcp, &read_query, now, mask) {
        Ok(found) => found,
        Err(e) => return Some(q::fail(call, e)),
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
        (&focus, &entries),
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
        .map(|(p, f)| json!({"project": p, "filter": f, "own": own}))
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
    turn["entries"] = focus
        .entries
        .iter()
        .chain(&entries)
        .filter(|e| cited.iter().any(|c| e["id"] == c.as_str()))
        .map(model_entry)
        .collect();
    let id = conversation.map_or_else(|| session.clone(), str::to_owned);
    let kept = kept::keep_turn(Path::new(&asks_file), &id, turn)?;
    // The entries as every other read gives them, those asked about first.
    let listed = asked.into_iter().chain(read.entries).map(without_detail);
    let shown: Vec<Value> = if crate::logs::cloud::agent::masks(&caller, &config) {
        listed.map(|e| mask_entry(&e)).collect()
    } else {
        listed.collect()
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
