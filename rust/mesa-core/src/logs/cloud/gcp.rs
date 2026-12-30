//! `logs gcp` (logs/cloud-service.ts `gcp`, gcp.ts `cloudLogs`): the newest Cloud Logs entries across
//! logs.gcp's projects; with `--services` the services an env logged in the last hour
//! (gcp-services.ts `cloudServices`).

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::say_data;
use crate::logs::cloud::gcloud::Error;
use crate::logs::cloud::query::Query;
use crate::logs::cloud::{agent, query as q};

pub fn answer(call: &Call) -> Option<ExitCode> {
    if call.values.given("services") {
        return services(call);
    }
    let mut query = match q::from_call(call) {
        Ok(query) => query,
        Err(code) => return Some(code),
    };
    query.before = call.values.value("before").map(str::to_owned);
    let (config, gcp) = match crate::logs::cloud::gcp_config(call) {
        Ok(found) => found,
        Err(code) => return Some(code),
    };
    let env = match q::env_of(&gcp, query.env.as_deref()) {
        Ok(env) => env,
        Err(e) => return Some(q::fail(call, e)),
    };
    let caller = match agent::caller_read(call) {
        Ok(caller) => caller,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let mut read_query = query.clone();
    read_query.env = Some(env.clone().unwrap_or_else(|| q::ALL_ENVS.into()));
    if let Err(code) = agent_gate(call, &caller, &config, &gcp, &read_query, env.as_deref()) {
        return Some(code);
    }
    if let Err(e) = crate::logs::cloud::google::access_token() {
        return Some(q::fail(call, e));
    }
    let read = match q::cloud_logs(&gcp, &read_query, crate::shared::state::now_ms()) {
        Ok(read) => read,
        Err(e) => return Some(q::fail(call, e)),
    };
    if let Err(code) = agent::keep_queries(call, &caller, &read.filters, &query.own()) {
        return Some(code);
    }
    let entries: Vec<Value> = if agent::masks(&caller, &config) {
        read.entries.iter().map(agent::mask_entry).collect()
    } else {
        read.entries
    };
    let mut text: Vec<String> = read
        .warnings
        .iter()
        .map(|w| format!("warning: {}", w["message"].as_str().unwrap_or_default()))
        .collect();
    for e in &entries {
        // cloud_entry's entries: time, severity, project and message strings.
        let field = |k: &str| e[k].as_str().unwrap_or_default();
        let service = e["service"].as_str().unwrap_or("-");
        let message = field("message").split('\n').next().unwrap_or_default();
        let (time, severity, project) = (field("time"), field("severity"), field("project"));
        text.push(format!("{time} {severity} {project}/{service} {message}"));
    }
    let text = if text.is_empty() {
        "no entries match".to_owned()
    } else {
        text.join("\n")
    };
    let data = json!({
        "projects": gcp["projects"],
        "env": env,
        "envs": q::envs(&gcp).keys().collect::<Vec<_>>(),
        "filters": read.filters,
        "entries": entries,
        "warnings": read.warnings,
    });
    Some(say_data(call.json, &data, &text))
}

/// `agentProdGate`: an agent's read of prod passes the prod gate; a person's needs none.
pub fn agent_gate(
    call: &Call,
    caller: &agent::Caller,
    config: &Value,
    gcp: &Value,
    query: &Query,
    env: Option<&str>,
) -> Result<(), ExitCode> {
    if !caller.in_window {
        return Ok(());
    }
    let filters = q::cloud_filters(gcp, query, crate::shared::state::now_ms())
        .map_err(|e| q::fail(call, e))?;
    let prod = agent::reads_prod(gcp, env);
    agent::prod_gate(call, config, &filters, prod)
}

/// `logs query` (cloud-service.ts `query`): the entries read, then the query a `cloud-logs` run
/// writes from them (logs/ask.rs).
pub fn query(call: &Call) -> Option<ExitCode> {
    let agent = match crate::agents::command::requested(call) {
        Ok(agent) => agent,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let mut query = match q::from_call(call) {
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
    query.env = Some(env.unwrap_or_else(|| q::ALL_ENVS.into()));
    query.limit = Some(200);
    crate::logs::cloud::ask::from_words(call, config, &gcp, &query, agent)
}

/// `gcpServices`: the services `--env` logged in the last hour in every project, with their kind.
fn services(call: &Call) -> Option<ExitCode> {
    let (_, gcp) = match crate::logs::cloud::gcp_config(call) {
        Ok(found) => found,
        Err(code) => return Some(code),
    };
    let name = match q::env_of(&gcp, call.values.value("env")) {
        Ok(name) => name,
        Err(e) => return Some(q::fail(call, e)),
    };
    if let Err(e) = crate::logs::cloud::google::access_token() {
        return Some(q::fail(call, e));
    }
    let query = Query {
        env: name.clone(),
        since: Some("1h".into()),
        ..Query::default()
    };
    let filter = match q::cloud_filter(&gcp, &query, crate::shared::state::now_ms(), &[]) {
        Ok(f) => f,
        Err(e) => return Some(q::fail(call, e)),
    };
    let own_label = gcp["service"].as_str().is_some_and(|s| !s.is_empty());
    let found = q::each_project(&q::projects(&gcp), |project| {
        std::thread::scope(|s| {
            let listed = (!own_label).then(|| s.spawn(|| listed(project)));
            let logged = logged(&gcp, project, &filter, own_label);
            let listed = match listed {
                Some(h) => h.join().unwrap_or_default(),
                None => Vec::new(),
            };
            logged.map(|logged| {
                let mut found: Vec<Value> = Vec::new();
                for service in logged.into_iter().chain(listed) {
                    if !found.iter().any(|f| f["name"] == service["name"]) {
                        found.push(service);
                    }
                }
                found
            })
        })
    });
    let (done, warnings) = match found {
        Ok(found) => found,
        Err(e) => return Some(q::fail(call, e)),
    };
    let mut all: Vec<Value> = done.into_iter().flat_map(|(_, v)| v).collect();
    let key = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
    all.sort_by(|a, b| {
        let by = |k| crate::shared::text::collate::locale_cmp(&key(a, k), &key(b, k));
        by("project").then_with(|| by("name"))
    });
    let rows: Vec<Vec<String>> = all
        .iter()
        .map(|s| {
            vec![
                format!("{}/{}", key(s, "project"), key(s, "name")),
                key(s, "kind"),
            ]
        })
        .collect();
    let rows: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let text = crate::cli::columns::columns(&rows).join("\n");
    let text = if text.is_empty() {
        "no services logged in the last hour".to_owned()
    } else {
        text
    };
    let data = json!({"env": name, "services": all, "warnings": warnings});
    Some(say_data(call.json, &data, &text))
}

/// gcp-services.ts `logged`: what `project`'s entries of the last hour name, with their kind.
fn logged(gcp: &Value, project: &str, filter: &str, own_label: bool) -> Result<Vec<Value>, Error> {
    let format = format!("value(resource.type,{})", q::service_paths(gcp).join(","));
    let limit = q::MAX_LIMIT.to_string();
    let args = [
        "logging",
        "read",
        filter,
        "--project",
        project,
        "--format",
        &format,
        "--limit",
        &limit,
    ];
    let out = crate::logs::cloud::gcloud::gcloud(project, &args)?;
    let mut found = Vec::new();
    for line in out.split('\n') {
        let mut values = line.split('\t');
        let kind_type = values.next().unwrap_or_default();
        let name = values
            .map(crate::shared::formats::schema::js_trim)
            .find(|v| !v.is_empty());
        let Some(name) = name else { continue };
        let kind = q::SERVICE_LABELS
            .iter()
            .find(|l| l.1 == kind_type)
            .map(|l| l.2)
            .filter(|_| !own_label);
        found.push(json!({"project": project, "name": name, "kind": kind}));
    }
    Ok(found)
}

/// gcp-services.ts `listed`: what `project`'s resources list; a listing that fails gives none.
fn listed(project: &str) -> Vec<Value> {
    let scope = format!("--scope=projects/{project}");
    let listings: [(&str, Vec<&str>, &str); 3] = [
        (
            "GKE",
            vec![
                "asset",
                "search-all-resources",
                &scope,
                "--asset-types=apps.k8s.io/Deployment",
                "--format",
                "json(displayName)",
            ],
            "displayName",
        ),
        (
            "Cloud Run",
            vec![
                "run",
                "services",
                "list",
                "--project",
                project,
                "--format",
                "json(metadata.name)",
            ],
            "metadata",
        ),
        (
            "App Engine",
            vec![
                "app",
                "services",
                "list",
                "--project",
                project,
                "--format",
                "json(id)",
            ],
            "id",
        ),
    ];
    let lists: Vec<Vec<Value>> = std::thread::scope(|s| {
        let handles: Vec<_> = listings
            .iter()
            .map(|(kind, argv, field)| {
                s.spawn(move || {
                    let rows = match crate::logs::cloud::gcloud::gcloud(project, argv) {
                        Ok(out) => crate::logs::cloud::gcloud::json_list(&out).unwrap_or_default(),
                        Err(_) => Vec::new(),
                    };
                    rows.iter()
                        .filter_map(|row| {
                            let value = row.get(field)?;
                            let name = match value {
                                Value::String(s) => Some(s.as_str()),
                                other => other.get("name").and_then(Value::as_str),
                            };
                            name.filter(|n| !n.is_empty())
                                .map(|n| json!({"project": project, "name": n, "kind": kind}))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect()
    });
    lists.concat()
}
