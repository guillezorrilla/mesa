//! Cloud Logs' reads (logs/gcp.ts): the query the shared flags give (the CLI's cloud-flags.ts
//! `queryOf`), the env, each GCP project's Logging filter (`cloudFilter`, `cloudFilters`,
//! filter-text.ts, since.ts), an entry as read (`cloudEntry`) and the newest entries across the
//! projects at once (`cloudLogs`, over gcloud.ts `eachProject`).

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::gcloud::Error;
use crate::gcp_config::CLOUD_SEVERITIES;
use crate::output::usage_error;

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

/// gcp.ts `NOT_FIELDS`: payload keys that are the entry itself, not context.
const NOT_FIELDS: [&str; 9] = [
    "message",
    "msg",
    "stack_trace",
    "stackTrace",
    "exception",
    "severity",
    "level",
    "time",
    "timestamp",
];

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
    Ok(Some(crate::gcp_config::js_object(pairs)))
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
    if let Some(refused) = crate::lookups::whole_flag(call, "limit") {
        return Err(refused);
    }
    let limit = call
        .values
        .value("limit")
        .and_then(|v| crate::schema::js_trim(v).parse().ok());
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
    })
}

/// A `MesaError('usage', message)` as core's error.
pub fn usage(message: String) -> Error {
    ("usage", message, None)
}

/// `logs.gcp.envs` in a JS object's key order.
pub fn envs(gcp: &Value) -> Map<String, Value> {
    let pairs = gcp["envs"].as_object().cloned().unwrap_or_default();
    crate::gcp_config::js_object(pairs.into_iter().collect())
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

/// `Date.parse(text)` for the ISO forms Logging and a person write: `Some(None)` for NaN (a
/// text with no digit), `None` where V8's lenient parser could read it otherwise (a local time,
/// a day past its month, another shape).
pub fn date_parse(text: &str) -> Option<Option<i64>> {
    let b = text.as_bytes();
    if !b.iter().any(u8::is_ascii_digit) {
        return Some(None);
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let d = b.get(r)?;
        d.iter()
            .all(u8::is_ascii_digit)
            .then(|| std::str::from_utf8(d).ok()?.parse().ok())?
    };
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (year, month, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=days_in).contains(&day) {
        return None;
    }
    let days = crate::daily::days_from_civil(year, month, day);
    if b.len() == 10 {
        return Some(Some(days * 86_400_000));
    }
    // V8 reads a space for the T, and a time with no zone as local time.
    if !matches!(b[10], b'T' | b' ') || b.get(13) != Some(&b':') {
        return None;
    }
    let (hour, minute) = (num(11..13)?, num(14..16)?);
    let (mut second, mut millis, mut at) = (0, 0, 16);
    if b.get(16) == Some(&b':') {
        second = num(17..19)?;
        at = 19;
        if b.get(19) == Some(&b'.') {
            let digits = b[20..].iter().take_while(|c| c.is_ascii_digit()).count();
            if digits == 0 {
                return None;
            }
            let first: String = text[20..20 + digits.min(3)].to_owned();
            millis = format!("{first:0<3}").parse().ok()?;
            at = 20 + digits;
        }
    }
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let ms = ((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000 + millis;
    let offset = match &text[at..] {
        "Z" => 0,
        "" => return Some(Some(crate::local_time::utc_of_local(ms)?)),
        // A comma before the fraction (Spring's) is NaN to V8.
        rest if rest.len() > 1
            && rest.starts_with(',')
            && rest[1..].bytes().all(|c| c.is_ascii_digit()) =>
        {
            return Some(None);
        }
        zone if (zone.len() == 6 || zone.len() == 5)
            && (zone.starts_with('+') || zone.starts_with('-')) =>
        {
            let z = zone.as_bytes();
            let part = |r: std::ops::Range<usize>| {
                z[r.clone()]
                    .iter()
                    .all(u8::is_ascii_digit)
                    .then(|| zone[r].parse::<i64>().ok())?
            };
            let colon = usize::from(z.len() == 6);
            let (h, m) = (part(1..3)?, part(3 + colon..5 + colon)?);
            if (colon == 1 && z[3] != b':') || h > 23 || m > 59 {
                return None;
            }
            let sign = if z[0] == b'-' { -1 } else { 1 };
            sign * (h * 60 + m) * 60_000
        }
        _ => return None,
    };
    Some(Some(ms - offset))
}

/// `new Date(ms).toISOString()` for years 0 to 9999; `None` past them.
pub fn iso(ms: i64) -> Option<String> {
    (-62_167_219_200_000..253_402_300_800_000)
        .contains(&ms)
        .then(|| crate::state::iso(ms))
}

/// since.ts `sinceTime`: an age counted back from `now`, else an ISO time; usage when neither.
pub fn since_time(since: &str, now: i64) -> Option<Result<String, Error>> {
    let unit = match since.as_bytes().last() {
        Some(b's') => Some(1),
        Some(b'm') => Some(60),
        Some(b'h') => Some(3600),
        Some(b'd') => Some(86_400),
        _ => None,
    };
    let digits = &since[..since.len().saturating_sub(1)];
    if let Some(unit) = unit
        && !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
    {
        // Past 15 digits the product leaves i64 and JS's exact doubles.
        let n: i64 = (digits.len() <= 15).then(|| digits.parse().ok())??;
        return Some(Ok(iso(now.checked_sub(n.checked_mul(unit * 1000)?)?)?));
    }
    match date_parse(since)? {
        Some(at) => Some(Ok(iso(at)?)),
        None => Some(Err(usage(format!(
            "--since must be an ISO time or an age such as 10m, not {since}"
        )))),
    }
}

/// gcp.ts `FIELD_KEY`: `/^[A-Za-z_]\w{0,63}$/`.
fn field_key(key: &str) -> bool {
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
) -> Option<Result<String, Error>> {
    let mut parts = Vec::new();
    match env_of(gcp, query.env.as_deref()) {
        Ok(Some(env)) => parts.push(format!("({})", envs(gcp)[&env].as_str()?)),
        Ok(None) => {}
        Err(e) => return Some(Err(e)),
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
            return Some(Err(usage(message)));
        }
        parts.push(format!("jsonPayload.{key}={}", quoted(&js_string(value)?)));
    }
    if let Some(filter) = query.filter.as_deref().filter(|f| !f.is_empty()) {
        if let Some(problem) = crate::gcp_config::filter_problem(filter) {
            let message = format!("--filter must be one Logging filter: it {problem}");
            return Some(Err(usage(message)));
        }
        parts.push(format!("({filter})"));
    }
    if let Some(text) = query.text.as_deref().filter(|t| !t.is_empty()) {
        parts.push(quoted(text));
    }
    if !query.all {
        parts.push(crate::logs_noise::own_services_filter());
    }
    match since_time(query.since.as_deref().unwrap_or("1h"), now)? {
        Ok(at) => parts.push(format!("timestamp>={}", quoted(&at))),
        Err(e) => return Some(Err(e)),
    }
    if let Some(before) = query.before.as_deref().filter(|b| !b.is_empty()) {
        match since_time(before, now)? {
            Ok(at) => parts.push(format!("timestamp<{}", quoted(&at))),
            Err(e) => return Some(Err(e)),
        }
    }
    Some(Ok(parts.join(" AND ")))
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
pub fn cloud_filters(
    gcp: &Value,
    query: &Query,
    now: i64,
) -> Option<Result<Map<String, Value>, Error>> {
    let picked = match services_by_project(gcp, query.services.as_deref()) {
        Ok(p) => p,
        Err(e) => return Some(Err(e)),
    };
    for project in query.projects.iter().flatten() {
        if let Err(e) = known_project(gcp, project) {
            return Some(Err(e));
        }
    }
    let mut filters = Vec::new();
    for p in projects(gcp) {
        let wanted = query.projects.as_ref().filter(|w| !w.is_empty());
        if (picked.is_none() || picked_in(&picked, &p).is_some())
            && wanted.is_none_or(|w| w.contains(&p))
        {
            let names = picked_in(&picked, &p).unwrap_or_default();
            match cloud_filter(gcp, query, now, names)? {
                Ok(filter) => filters.push((p, json!(filter))),
                Err(e) => return Some(Err(e)),
            }
        }
    }
    Some(Ok(crate::gcp_config::js_object(filters)))
}

/// JS `String(value)` of a scalar; `None` for an object or a list.
pub fn js_string(value: &Value) -> Option<String> {
    Some(match value {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => cli_help::js::number_to_string(n.as_f64()?),
        _ => return None,
    })
}

/// `text.slice(0, max)` in UTF-16 units; `None` where the cut splits a surrogate pair.
pub fn slice16(text: &str, max: usize) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() <= max {
        return Some(text.to_owned());
    }
    String::from_utf16(&units[..max]).ok()
}

/// yaml-file.ts `valueAt`: the value at a dotted path, `None` for undefined; a string's
/// own properties (a code unit, its length) are read as JS reads them.
pub fn value_at(data: &Value, dotted: &str) -> Option<Value> {
    let index =
        |k: &str| -> Option<usize> { k.parse().ok().filter(|_| k == "0" || !k.starts_with('0')) };
    let mut node = data.clone();
    for k in dotted.split('.') {
        node = match node {
            Value::Object(mut map) => map.remove(k)?,
            Value::Array(mut items) => {
                let i = index(k).filter(|i| *i < items.len())?;
                items.swap_remove(i)
            }
            Value::String(s) => {
                let units: Vec<u16> = s.encode_utf16().collect();
                if k == "length" {
                    json!(units.len())
                } else {
                    json!(String::from_utf16(&[*units.get(index(k)?)?]).ok()?)
                }
            }
            _ => return None,
        };
    }
    Some(node)
}

/// A non-empty string's text, as `typeof v === 'string' && v` keeps it.
pub fn text_of(value: Option<Value>) -> Option<String> {
    value?.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

/// `value` with each object's keys in a JS object's order, as `JSON.stringify` writes them.
pub fn js_ordered(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(js_ordered).collect()),
        Value::Object(map) => Value::Object(crate::gcp_config::js_object(
            map.iter()
                .map(|(k, v)| (k.clone(), js_ordered(v)))
                .collect(),
        )),
        other => other.clone(),
    }
}

/// gcp.ts `cloudEntry`: one entry as gcloud prints it, read; `None` where JS would read it apart.
pub fn cloud_entry(raw: &Value, gcp: &Value, project: &str) -> Option<Value> {
    let json = raw.get("jsonPayload").filter(|v| !v.is_null());
    let service = service_paths(gcp)
        .iter()
        .find_map(|path| text_of(value_at(raw, path)));
    let scalar = |k: &str, or: &str| match raw.get(k).filter(|v| !v.is_null()) {
        None => Some(or.to_owned()),
        Some(v) => js_string(v),
    };
    let message = match (
        json.and_then(|j| j.get("message")).and_then(Value::as_str),
        raw.get("textPayload").and_then(Value::as_str),
    ) {
        (Some(m), _) if json.is_some_and(Value::is_object) => m.to_owned(),
        (_, Some(t)) => t.to_owned(),
        _ => {
            let payload = json
                .or(raw.get("protoPayload").filter(|v| !v.is_null()))
                .cloned()
                .unwrap_or(json!({}));
            crate::js_json::compact(&js_ordered(&payload))
        }
    };
    let mut fields = Map::new();
    if let Some(Value::Object(payload)) = json {
        for (key, value) in payload {
            if fields.len() >= 20 {
                break;
            }
            if NOT_FIELDS.contains(&key.as_str()) || !field_key(key) {
                continue;
            }
            if matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_)) {
                fields.insert(key.clone(), json!(slice16(&js_string(value)?, 200)?));
            }
        }
    }
    let labels = raw.get("labels");
    let revision = text_of(value_at(raw, "resource.labels.revision_name"))
        .or_else(|| text_of(value_at(raw, "resource.labels.version_id")))
        .or_else(|| {
            labels
                .and_then(|l| l.get("k8s-pod/pod-template-hash"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        });
    if let Some(revision) = revision {
        fields.insert("revision".into(), json!(slice16(&revision, 200)?));
    }
    Some(json!({
        "project": project,
        "id": scalar("insertId", "")?,
        "time": scalar("timestamp", "")?,
        "severity": scalar("severity", "DEFAULT")?,
        "service": service,
        "message": message,
        "trace": raw.get("trace").and_then(Value::as_str),
        "fields": fields,
    }))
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
/// every one failed. `None` when any read was unsure.
pub fn each_project<T: Send>(
    projects: &[String],
    read: impl Fn(&str) -> Option<Result<T, Error>> + Sync,
) -> Option<Result<Each<T>, Error>> {
    let settled: Vec<Option<Result<T, Error>>> = std::thread::scope(|s| {
        let handles: Vec<_> = projects
            .iter()
            .map(|p| {
                let read = &read;
                s.spawn(move || read(p))
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().ok().flatten())
            .collect()
    });
    let mut done = Vec::new();
    let mut warnings = Vec::new();
    let mut first = None;
    for (project, result) in projects.iter().zip(settled) {
        match result? {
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
        return Some(Err(e));
    }
    Some(Ok((done, warnings)))
}

/// What a read gives: each project's filter, the entries newest first, and the warnings.
pub struct Read {
    pub filters: Map<String, Value>,
    pub entries: Vec<Value>,
    pub warnings: Vec<Value>,
}

/// gcp.ts `cloudLogs`: the newest entries `query` picks across the projects, merged newest first.
pub fn cloud_logs(gcp: &Value, query: &Query, now: i64) -> Option<Result<Read, Error>> {
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        let message = format!("--limit must be 1 to {MAX_LIMIT}, not {limit}");
        return Some(Err(usage(message)));
    }
    let filters = match cloud_filters(gcp, query, now)? {
        Ok(f) => f,
        Err(e) => return Some(Err(e)),
    };
    let projects: Vec<String> = filters.keys().cloned().collect();
    let read = each_project(&projects, |project| {
        let filter = filters[project].as_str()?;
        let limit = limit.to_string();
        let args = [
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
        let out = match crate::gcloud::gcloud(project, &args)? {
            Ok(out) => out,
            Err(e) => return Some(Err(e)),
        };
        let rows = match crate::gcloud::json_list(&out)? {
            Ok(rows) => rows,
            Err(e) => return Some(Err(e)),
        };
        let entries: Option<Vec<Value>> = rows
            .iter()
            .map(|raw| cloud_entry(raw, gcp, project))
            .collect();
        Some(Ok(entries?))
    })?;
    let (done, warnings) = match read {
        Ok(read) => read,
        Err(e) => return Some(Err(e)),
    };
    let mut entries: Vec<(Option<i64>, Value)> = Vec::new();
    for (_, list) in done {
        for entry in list {
            let at = date_parse(entry["time"].as_str()?)?;
            entries.push((at, entry));
        }
    }
    sort_by_time(&mut entries, true);
    entries.truncate(limit as usize);
    Some(Ok(Read {
        filters,
        entries: entries.into_iter().map(|(_, e)| e).collect(),
        warnings,
    }))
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
    crate::gcloud::fail(call, e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_ages() {
        assert_eq!(date_parse("abc"), Some(None));
        assert_eq!(
            date_parse("2026-12-12T10:00:00.123456789Z"),
            Some(Some(1_797_069_600_123))
        );
        assert_eq!(
            date_parse("2026-12-12T10:00:00+01:00"),
            Some(Some(1_797_066_000_000))
        );
        assert_eq!(date_parse("2026-12-12"), Some(Some(1_797_033_600_000)));
        assert_eq!(date_parse("2026-02-30"), None);
        assert_eq!(date_parse("2026-12-12T10:00:00,123"), Some(None));
        assert_eq!(
            date_parse("2026-12-12 10:00:00+0100"),
            Some(Some(1_797_066_000_000))
        );
        let now = 1_797_069_600_000;
        assert_eq!(
            since_time("1h", now).unwrap().unwrap(),
            "2026-12-12T09:00:00.000Z"
        );
        assert_eq!(since_time("x", now).unwrap().unwrap_err().0, "usage");
        assert_eq!(slice16("ab", 1).as_deref(), Some("a"));
        assert_eq!(slice16("a\u{1F600}", 2), None);
        let raw = json!({"s": "abc"});
        assert_eq!(value_at(&raw, "s.length").unwrap(), json!(3));
        assert_eq!(value_at(&raw, "s.1").unwrap(), json!("b"));
    }
}
