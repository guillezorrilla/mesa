//! Cloud Logs' reads (logs/gcp.ts): the query the shared flags give (the CLI's cloud-flags.ts
//! `queryOf`), the env, each GCP project's Logging filter (`cloudFilter`, `cloudFilters`,
//! filter-text.ts) and the newest entries (entry.rs) across the projects at once (`cloudLogs`, over
//! gcloud.ts `eachProject`).

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::usage_error;
use crate::logs::cloud::config::CLOUD_SEVERITIES;
use crate::logs::cloud::entry::{cloud_entry, js_string};
use crate::logs::cloud::gcloud::Error;
use crate::logs::cloud::since::{date_parse, since_time};

/// gcp.ts `CLOUD_MAX_LIMIT`.
pub const MAX_LIMIT: u64 = 1000;
const DEFAULT_LIMIT: u64 = 200;
/// gcp-config.ts `ALL_ENVS`: no env filter.
pub const ALL_ENVS: &str = "*";
/// filter-text.ts `SERVICE_LABELS`: each kind's service label, resource type and name.
pub const SERVICE_LABELS: [(&str, &str, &str); 3] = [
    ("resource.labels.container_name", "k8s_container", "GKE"),
    (
        "resource.labels.service_name",
        "cloud_run_revision",
        "Cloud Run",
    ),
    ("resource.labels.module_id", "gae_app", "App Engine"),
];
/// cloud-entry.ts `SEVERITIES`: Cloud Logging's severities, the worst first.
pub const SEVERITIES: [&str; 9] = [
    "EMERGENCY",
    "ALERT",
    "CRITICAL",
    "ERROR",
    "WARNING",
    "NOTICE",
    "INFO",
    "DEBUG",
    "DEFAULT",
];

/// cloud-entry.ts `severityRank`: where `severity` sorts, the worst first; an unknown one last.
pub fn severity_rank(severity: &str) -> usize {
    SEVERITIES
        .iter()
        .position(|s| *s == severity)
        .unwrap_or(SEVERITIES.len())
}

/// `CloudQuery`, each part as the CLI hands it over (undefined is `None`).
#[derive(Clone, Default)]
pub struct Query {
    pub env: Option<String>,
    pub services: Option<Vec<String>>,
    pub trace: Option<String>,
    pub fields: Option<Map<String, Value>>,
    pub filter: Option<String>,
    pub projects: Option<Vec<String>>,
    pub all: bool,
    pub severity: Option<String>,
    pub text: Option<String>,
    pub since: Option<String>,
    pub limit: Option<u64>,
    pub before: Option<String>,
    /// The oldest entries up to the limit are read, not the newest.
    pub oldest_first: bool,
}

impl Query {
    /// own-filters.ts `ownOf`: the filters a person sets, those given.
    pub fn own(&self) -> Value {
        let mut own = Map::new();
        let mut put = |k: &str, v: Option<Value>| {
            if let Some(v) = v {
                own.insert(k.to_owned(), v);
            }
        };
        put("filter", self.filter.as_ref().map(|v| json!(v)));
        put("severity", self.severity.as_ref().map(|v| json!(v)));
        put("text", self.text.as_ref().map(|v| json!(v)));
        put("fields", self.fields.clone().map(Value::Object));
        put("services", self.services.as_ref().map(|v| json!(v)));
        put("trace", self.trace.as_ref().map(|v| json!(v)));
        Value::Object(own)
    }
}

/// cloud-flags.ts `pairsOf`: repeated `name=value` flags as a JS record; `None` when none.
pub fn pairs(call: &Call, name: &str) -> Result<Option<Map<String, Value>>, ExitCode> {
    let given = call.values.values(name);
    if given.is_empty() {
        return Ok(None);
    }
    let mut pairs = Vec::new();
    for pair in given {
        let Some(at) = pair.find('=').filter(|&at| at > 0) else {
            let message = format!("--{name} must be name=value, not {pair}");
            return Err(usage_error(call.json, &message));
        };
        pairs.push((pair[..at].to_owned(), json!(pair[at + 1..])));
    }
    Ok(Some(crate::logs::cloud::config::js_object(pairs)))
}

/// cloud-flags.ts `queryOf`: the shared flags read, `--field`, then `--severity`, then
/// `--limit` checked.
pub fn from_call(call: &Call) -> Result<Query, ExitCode> {
    let many = |name: &str| {
        let given = call.values.values(name);
        (!given.is_empty()).then(|| given.iter().map(|s| (*s).to_owned()).collect())
    };
    let one = |name: &str| call.values.value(name).map(str::to_owned);
    let fields = pairs(call, "field")?;
    let severity = match call.values.value("severity") {
        None => None,
        Some(value) => {
            let lower = value.to_lowercase();
            if !CLOUD_SEVERITIES.contains(&lower.as_str()) {
                let message = format!(
                    "--severity must be one of {}, not {value}",
                    CLOUD_SEVERITIES.join(", ")
                );
                return Err(usage_error(call.json, &message));
            }
            Some(lower)
        }
    };
    if let Some(refused) = crate::sessions::record::lookups::whole_flag(call, "limit") {
        return Err(refused);
    }
    let limit = call
        .values
        .value("limit")
        .and_then(|v| crate::shared::formats::schema::js_trim(v).parse().ok());
    Ok(Query {
        env: one("env"),
        services: many("service"),
        trace: one("trace"),
        fields,
        filter: one("filter"),
        projects: many("project"),
        all: call.values.given("all"),
        severity,
        text: one("text"),
        since: one("since"),
        limit,
        before: None,
        oldest_first: false,
    })
}

/// A `MesaError('usage', message)` as core's error.
pub fn usage(message: String) -> Error {
    ("usage", message, None)
}

/// `logs.gcp.envs` in a JS object's key order.
pub fn envs(gcp: &Value) -> Map<String, Value> {
    let pairs = gcp["envs"].as_object().cloned().unwrap_or_default();
    crate::logs::cloud::config::js_object(pairs.into_iter().collect())
}

/// The strings of `logs.gcp.projects`.
pub fn projects(gcp: &Value) -> Vec<String> {
    gcp["projects"]
        .as_array()
        .map(|p| {
            p.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// gcp.ts `envOf`: the env `env` names, else the first; none with none or for every env.
pub fn env_of(gcp: &Value, env: Option<&str>) -> Result<Option<String>, Error> {
    let envs = envs(gcp);
    match env {
        None => Ok(envs.keys().next().cloned()),
        Some(ALL_ENVS) => Ok(None),
        Some(env) if envs.contains_key(env) => Ok(Some(env.to_owned())),
        Some(env) => {
            let names: Vec<&str> = envs.keys().map(String::as_str).collect();
            let names = if names.is_empty() {
                "none".to_owned()
            } else {
                names.join(", ")
            };
            Err(usage(format!("no env {env} in logs.gcp.envs: {names}")))
        }
    }
}

/// filter-text.ts `quoted`: `value` inside a Logging filter's double quotes.
pub fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// filter-text.ts `servicePaths`: logs.gcp.service when set, else each kind's label.
pub fn service_paths(gcp: &Value) -> Vec<String> {
    match gcp["service"].as_str().filter(|s| !s.is_empty()) {
        Some(path) => vec![path.to_owned()],
        None => SERVICE_LABELS.iter().map(|l| l.0.to_owned()).collect(),
    }
}

/// gcp.ts `FIELD_KEY`: `/^[A-Za-z_]\w{0,63}$/`.
pub(super) fn field_key(key: &str) -> bool {
    let b = key.as_bytes();
    b.first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && b.len() <= 64
        && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

/// gcp.ts `cloudFilter`: `query`'s Logging filter in one project, `names` its picked services.
pub fn cloud_filter(
    gcp: &Value,
    query: &Query,
    now: i64,
    names: &[String],
) -> Result<String, Error> {
    let mut parts = Vec::new();
    if let Some(env) = env_of(gcp, query.env.as_deref())? {
        let filter = envs(gcp)[&env].as_str().unwrap_or_default().to_owned();
        parts.push(format!("({filter})"));
    }
    let paths = service_paths(gcp);
    let service: Vec<String> = names
        .iter()
        .flat_map(|name| paths.iter().map(move |p| format!("{p}={}", quoted(name))))
        .collect();
    if service.len() > 1 {
        parts.push(format!("({})", service.join(" OR ")));
    } else {
        parts.extend(service);
    }
    if let Some(severity) = &query.severity {
        parts.push(format!("severity>={}", severity.to_uppercase()));
    }
    if let Some(trace) = query.trace.as_deref().filter(|t| !t.is_empty()) {
        parts.push(format!("trace:{}", quoted(trace)));
    }
    for (key, value) in query.fields.iter().flatten() {
        if !field_key(key) {
            let message = format!("{key} is not a field name a filter can use");
            return Err(usage(message));
        }
        parts.push(format!("jsonPayload.{key}={}", quoted(&js_string(value))));
    }
    if let Some(filter) = query.filter.as_deref().filter(|f| !f.is_empty()) {
        if let Some(problem) = crate::logs::cloud::config::filter_problem(filter) {
            let message = format!("--filter must be one Logging filter: it {problem}");
            return Err(usage(message));
        }
        parts.push(format!("({filter})"));
    }
    if let Some(text) = query.text.as_deref().filter(|t| !t.is_empty()) {
        parts.push(quoted(text));
    }
    if !query.all {
        parts.push(crate::logs::cloud::noise::own_services_filter());
    }
    let at = since_time(query.since.as_deref().unwrap_or("1h"), now)?;
    parts.push(format!("timestamp>={}", quoted(&at)));
    if let Some(before) = query.before.as_deref().filter(|b| !b.is_empty()) {
        let at = since_time(before, now)?;
        parts.push(format!("timestamp<{}", quoted(&at)));
    }
    Ok(parts.join(" AND "))
}

/// The picked services by project, in a JS Map's order.
pub type Picked = Vec<(String, Vec<String>)>;

/// `knownProject`: usage naming logs.gcp.projects for one not there.
fn known_project(gcp: &Value, project: &str) -> Result<(), Error> {
    let known = projects(gcp);
    if known.iter().any(|p| p == project) {
        return Ok(());
    }
    let message = format!(
        "no GCP project {project} in logs.gcp.projects: {}",
        known.join(", ")
    );
    Err(usage(message))
}

/// gcp.ts `servicesByProject`: `refs` by project, each project checked; `None` for all.
pub fn services_by_project(gcp: &Value, refs: Option<&[String]>) -> Result<Option<Picked>, Error> {
    let Some(refs) = refs.filter(|r| !r.is_empty()) else {
        return Ok(None);
    };
    let mut by: Picked = Vec::new();
    for r in refs {
        let at = r.find('/');
        let Some(at) = at.filter(|&at| at >= 1 && at + 1 != r.len()) else {
            return Err(usage(format!(
                "--service must be <project>/<name>, not {r}"
            )));
        };
        let project = &r[..at];
        known_project(gcp, project)?;
        let name = r[at + 1..].to_owned();
        match by.iter_mut().find(|(p, _)| p == project) {
            Some((_, names)) => names.push(name),
            None => by.push((project.to_owned(), vec![name])),
        }
    }
    Ok(Some(by))
}

/// `picked.get(project)`.
pub fn picked_in<'a>(picked: &'a Option<Picked>, project: &str) -> Option<&'a [String]> {
    picked
        .as_ref()?
        .iter()
        .find(|(p, _)| p == project)
        .map(|(_, n)| n.as_slice())
}

/// gcp.ts `cloudFilters`: the filter of each GCP project `query` reads, in a JS object's order.
pub fn cloud_filters(gcp: &Value, query: &Query, now: i64) -> Result<Map<String, Value>, Error> {
    let picked = services_by_project(gcp, query.services.as_deref())?;
    for project in query.projects.iter().flatten() {
        known_project(gcp, project)?;
    }
    let mut filters = Vec::new();
    for p in projects(gcp) {
        let wanted = query.projects.as_ref().filter(|w| !w.is_empty());
        if (picked.is_none() || picked_in(&picked, &p).is_some())
            && wanted.is_none_or(|w| w.contains(&p))
        {
            let names = picked_in(&picked, &p).unwrap_or_default();
            let filter = cloud_filter(gcp, query, now, names)?;
            filters.push((p, json!(filter)));
        }
    }
    Ok(crate::logs::cloud::config::js_object(filters))
}

/// gcloud.ts `warningOf`: a project's failure as a warning, with its fix when known.
pub fn warning_of(project: &str, (_, message, details): &Error) -> Value {
    let mut warning = json!({"project": project, "message": message});
    for key in ["fix", "action"] {
        if let Some(v) = details
            .as_ref()
            .and_then(|d| d.get(key))
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
        {
            warning[key] = json!(v);
        }
    }
    warning
}

/// What each project gave, and a warning for each that failed.
pub type Each<T> = (Vec<(String, T)>, Vec<Value>);

/// gcloud.ts `eachProject`: `read` in each project at once; the first failure itself when
/// every one failed. A read that panicked fails as internal.
pub fn each_project<T: Send>(
    projects: &[String],
    read: impl Fn(&str) -> Result<T, Error> + Sync,
) -> Result<Each<T>, Error> {
    let settled: Vec<Result<T, Error>> = std::thread::scope(|s| {
        let handles: Vec<_> = projects
            .iter()
            .map(|p| {
                let read = &read;
                s.spawn(move || read(p))
            })
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err(("internal", "a project's read failed".into(), None)))
            })
            .collect()
    });
    let mut done = Vec::new();
    let mut warnings = Vec::new();
    let mut first = None;
    for (project, result) in projects.iter().zip(settled) {
        match result {
            Ok(value) => done.push((project.clone(), value)),
            Err(e) => {
                warnings.push(warning_of(project, &e));
                first.get_or_insert(e);
            }
        }
    }
    if done.is_empty()
        && let Some(e) = first
    {
        return Err(e);
    }
    Ok((done, warnings))
}

/// What a read gives: each project's filter, the entries newest first, and the warnings.
pub struct Read {
    pub filters: Map<String, Value>,
    pub entries: Vec<Value>,
    pub warnings: Vec<Value>,
}

/// gcp.ts `cloudLogs`: the newest entries `query` picks across the projects, merged newest first.
pub fn cloud_logs(gcp: &Value, query: &Query, now: i64) -> Result<Read, Error> {
    cloud_logs_as(gcp, query, now, |raw, project| {
        cloud_entry(raw, gcp, project)
    })
}

/// `cloud_logs`, each raw entry of a project read by `entry`.
pub(super) fn cloud_logs_as(
    gcp: &Value,
    query: &Query,
    now: i64,
    entry: impl Fn(&Value, &str) -> Value + Sync,
) -> Result<Read, Error> {
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        let message = format!("--limit must be 1 to {MAX_LIMIT}, not {limit}");
        return Err(usage(message));
    }
    let filters = cloud_filters(gcp, query, now)?;
    let projects: Vec<String> = filters.keys().cloned().collect();
    let (done, warnings) = each_project(&projects, |project| {
        let filter = filters[project].as_str().unwrap_or_default();
        let limit = limit.to_string();
        let mut args = vec![
            "logging",
            "read",
            filter,
            "--project",
            project,
            "--format",
            "json",
            "--limit",
            &limit,
        ];
        if query.oldest_first {
            args.extend(["--order", "asc"]);
        }
        let out = crate::logs::cloud::gcloud::gcloud(project, &args)?;
        let rows = crate::logs::cloud::gcloud::json_list(&out)?;
        Ok(rows
            .iter()
            .map(|raw| entry(raw, project))
            .collect::<Vec<_>>())
    })?;
    let mut entries: Vec<(Option<i64>, Value)> = Vec::new();
    for (_, list) in done {
        for entry in list {
            let at = date_parse(entry["time"].as_str().unwrap_or_default());
            entries.push((at, entry));
        }
    }
    sort_by_time(&mut entries, !query.oldest_first);
    entries.truncate(limit as usize);
    Ok(Read {
        filters,
        entries: entries.into_iter().map(|(_, e)| e).collect(),
        warnings,
    })
}

/// `sort((a, b) => Date.parse(a.time) - Date.parse(b.time))` (or newest first), as V8 sorts with NaN.
pub fn sort_by_time<T>(items: &mut [(Option<i64>, T)], newest_first: bool) {
    profile_paths::js::sort(items, |a, b| {
        let (x, y) = if newest_first {
            (&b.0, &a.0)
        } else {
            (&a.0, &b.0)
        };
        match (x, y) {
            (Some(x), Some(y)) => (x - y) as f64,
            _ => f64::NAN,
        }
    });
}

/// A core error as the answer.
pub fn fail(call: &Call, e: Error) -> ExitCode {
    crate::logs::cloud::gcloud::fail(call, e)
}
