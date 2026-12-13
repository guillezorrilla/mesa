//! `logs gcp` (logs/cloud-service.ts `gcp`, gcp.ts `cloudLogs`): the newest Cloud Logs entries across
//! logs.gcp's projects; with `--services` the services an env logged in the last hour
//! (gcp-services.ts `cloudServices`).

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cloud_agent;
use crate::cloud_query::{self as q, Query};
use crate::dispatch::Call;
use crate::gcloud::Error;
use crate::output::say_data;

pub fn answer(call: &Call) -> Option<ExitCode> {
    if call.values.given("services") {
        return services(call);
    }
    let mut query = match q::from_call(call) {
        Ok(query) => query,
        Err(code) => return Some(code),
    };
    query.before = call.values.value("before").map(str::to_owned);
    let (config, gcp) = match crate::logs_cloud::gcp_config(call)? {
        Ok(found) => found,
        Err(code) => return Some(code),
    };
    let env = match q::env_of(&gcp, query.env.as_deref()) {
        Ok(env) => env,
        Err(e) => return Some(q::fail(call, e)),
    };
    let caller = cloud_agent::caller(call)?;
    let mut read_query = query.clone();
    read_query.env = Some(env.clone().unwrap_or_else(|| q::ALL_ENVS.into()));
    if let Err(code) = agent_gate(call, &caller, &config, &gcp, &read_query, env.as_deref())? {
        return Some(code);
    }
    if let Err(e) = crate::google::access_token()? {
        return Some(q::fail(call, e));
    }
    let read = match q::cloud_logs(&gcp, &read_query, crate::state::now_ms())? {
        Ok(read) => read,
        Err(e) => return Some(q::fail(call, e)),
    };
    cloud_agent::keep_queries(call, &caller, &read.filters, &query.own())?;
    let entries: Vec<Value> = if cloud_agent::masks(&caller, &config) {
        read.entries.iter().map(cloud_agent::mask_entry).collect()
    } else {
        read.entries
    };
    let mut text: Vec<String> = read
        .warnings
        .iter()
        .map(|w| format!("warning: {}", w["message"].as_str().unwrap_or_default()))
        .collect();
    for e in &entries {
        let service = e["service"].as_str().unwrap_or("-");
        let message = e["message"]
            .as_str()?
            .split('\n')
            .next()
            .unwrap_or_default();
        let (time, severity, project) = (
            e["time"].as_str()?,
            e["severity"].as_str()?,
            e["project"].as_str()?,
        );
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
    caller: &cloud_agent::Caller,
    config: &Value,
    gcp: &Value,
    query: &Query,
    env: Option<&str>,
) -> Option<Result<(), ExitCode>> {
    if !caller.in_window {
        return Some(Ok(()));
    }
    let filters = match q::cloud_filters(gcp, query, crate::state::now_ms())? {
        Ok(f) => f,
        Err(e) => return Some(Err(q::fail(call, e))),
    };
    let prod = cloud_agent::reads_prod(gcp, env);
    Some(cloud_agent::prod_gate(call, config, &filters, prod))
}

/// `logs query` (cloud-service.ts `query`): its checks before the read. The read and the query the model
/// writes from it (`queryFromWords` over `runText`, a headless Ask run) are the original's.
pub fn query(call: &Call) -> Option<ExitCode> {
    let mut query = match q::from_call(call) {
        Ok(query) => query,
        Err(code) => return Some(code),
    };
    let (_, gcp) = match crate::logs_cloud::gcp_config(call)? {
        Ok(found) => found,
        Err(code) => return Some(code),
    };
    let env = match q::env_of(&gcp, query.env.as_deref()) {
        Ok(env) => env,
        Err(e) => return Some(q::fail(call, e)),
    };
    query.env = Some(env.unwrap_or_else(|| q::ALL_ENVS.into()));
    query.limit = Some(200);
    if let Err(e) = q::cloud_filters(&gcp, &query, crate::state::now_ms())? {
        return Some(q::fail(call, e));
    }
    None
}

/// `gcpServices`: the services `--env` logged in the last hour in every project, with their kind.
fn services(call: &Call) -> Option<ExitCode> {
    let (_, gcp) = match crate::logs_cloud::gcp_config(call)? {
        Ok(found) => found,
        Err(code) => return Some(code),
    };
    let name = match q::env_of(&gcp, call.values.value("env")) {
        Ok(name) => name,
        Err(e) => return Some(q::fail(call, e)),
    };
    if let Err(e) = crate::google::access_token()? {
        return Some(q::fail(call, e));
    }
    let query = Query {
        env: name.clone(),
        since: Some("1h".into()),
        ..Query::default()
    };
    let filter = match q::cloud_filter(&gcp, &query, crate::state::now_ms(), &[])? {
        Ok(f) => f,
        Err(e) => return Some(q::fail(call, e)),
    };
    let own_label = gcp["service"].as_str().is_some_and(|s| !s.is_empty());
    let found = q::each_project(&q::projects(&gcp), |project| {
        std::thread::scope(|s| {
            let listed = (!own_label).then(|| s.spawn(|| listed(project)));
            let logged = logged(&gcp, project, &filter, own_label);
            let listed = match listed {
                Some(h) => h.join().ok()??,
                None => Vec::new(),
            };
            let logged = match logged? {
                Ok(l) => l,
                Err(e) => return Some(Err(e)),
            };
            let mut found: Vec<Value> = Vec::new();
            for service in logged.into_iter().chain(listed) {
                if !found.iter().any(|f| f["name"] == service["name"]) {
                    found.push(service);
                }
            }
            Some(Ok(found))
        })
    })?;
    let (done, warnings) = match found {
        Ok(found) => found,
        Err(e) => return Some(q::fail(call, e)),
    };
    let mut all: Vec<Value> = done.into_iter().flat_map(|(_, v)| v).collect();
    let key = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
    for s in &all {
        crate::collate::locale_cmp(&key(s, "project"), &key(s, "name"))?;
    }
    all.sort_by(|a, b| {
        let by = |k| {
            crate::collate::locale_cmp(&key(a, k), &key(b, k)).unwrap_or(std::cmp::Ordering::Equal)
        };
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
    let text = crate::columns::columns(&rows).join("\n");
    let text = if text.is_empty() {
        "no services logged in the last hour".to_owned()
    } else {
        text
    };
    let data = json!({"env": name, "services": all, "warnings": warnings});
    Some(say_data(call.json, &data, &text))
}

/// gcp-services.ts `logged`: what `project`'s entries of the last hour name, with their kind.
fn logged(
    gcp: &Value,
    project: &str,
    filter: &str,
    own_label: bool,
) -> Option<Result<Vec<Value>, Error>> {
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
    let out = match crate::gcloud::gcloud(project, &args)? {
        Ok(out) => out,
        Err(e) => return Some(Err(e)),
    };
    let mut found = Vec::new();
    for line in out.split('\n') {
        let mut values = line.split('\t');
        let kind_type = values.next().unwrap_or_default();
        let name = values.map(crate::schema::js_trim).find(|v| !v.is_empty());
        let Some(name) = name else { continue };
        let kind = q::SERVICE_LABELS
            .iter()
            .find(|l| l.1 == kind_type)
            .map(|l| l.2)
            .filter(|_| !own_label);
        found.push(json!({"project": project, "name": name, "kind": kind}));
    }
    Some(Ok(found))
}

/// gcp-services.ts `listed`: what `project`'s resources list; a listing that fails gives none.
fn listed(project: &str) -> Option<Vec<Value>> {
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
    let lists: Vec<Option<Vec<Value>>> = std::thread::scope(|s| {
        let handles: Vec<_> = listings
            .iter()
            .map(|(kind, argv, field)| {
                s.spawn(move || {
                    let rows = match crate::gcloud::gcloud(project, argv)? {
                        Ok(out) => crate::gcloud::json_list(&out)?.unwrap_or_default(),
                        Err(_) => Vec::new(),
                    };
                    Some(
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
                            .collect(),
                    )
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().ok().flatten())
            .collect()
    });
    Some(lists.into_iter().collect::<Option<Vec<_>>>()?.concat())
}
