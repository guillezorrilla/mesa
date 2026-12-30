//! `logs volume` (logs/volume.ts `cloudVolume`): how many entries the query's whole range holds,
//! by severity, service and time, from Cloud Monitoring's log_entry_count; a query Monitoring cannot
//! apply says why it is not counted.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::logs::cloud::counts::monitoring_filter::{Mapped, monitoring_filter};
use crate::logs::cloud::gcloud::Error;
use crate::logs::cloud::noise;
use crate::logs::cloud::query as q;
use crate::logs::cloud::query::{Query, SERVICE_LABELS, severity_rank};
use crate::logs::cloud::since;
use crate::shared::at_once::at_once;

const METRIC: &str = "logging.googleapis.com/log_entry_count";
/// Bar widths for the series, in seconds: the first giving at most 60 bars over the range.
const STEPS: [i64; 6] = [60, 300, 600, 1800, 3600, 10_800];

pub fn answer(call: &Call) -> Option<ExitCode> {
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
    let mut query = query;
    query.env = Some(env.clone().unwrap_or_else(|| q::ALL_ENVS.into()));
    let caller = match crate::logs::cloud::agent::caller_read(call) {
        Ok(caller) => caller,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    let gate =
        crate::logs::cloud::gcp::agent_gate(call, &caller, &config, &gcp, &query, env.as_deref());
    if let Err(code) = gate {
        return Some(code);
    }
    let found = match volume(&gcp, &query) {
        Ok(found) => found,
        Err(e) => return Some(q::fail(call, e)),
    };
    let text = if found["counted"] == json!(true) {
        let mut lines: Vec<String> = found["warnings"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|w| format!("warning: {}", w["message"].as_str().unwrap_or_default()))
            .collect();
        for s in found["severities"].as_array().into_iter().flatten() {
            let count = cli_help::js::number_to_string(s["count"].as_f64().unwrap_or_default());
            lines.push(format!(
                "{} {count}",
                s["severity"].as_str().unwrap_or_default()
            ));
        }
        lines.join("\n")
    } else {
        format!("not counted: {}", found["why"].as_str().unwrap_or_default())
    };
    Some(crate::cli::output::say_data(call.json, &found, &text))
}

fn not_counted(why: &str, warnings: Vec<Value>) -> Value {
    json!({"counted": false, "why": why, "severities": [], "series": [], "stepMs": 0, "warnings": warnings})
}

/// `filterFor`: the Monitoring filters for `query` in one project, whose counts add up, or why it has
/// none.
fn filter_for(
    gcp: &Value,
    query: &Query,
    names: Option<&[String]>,
) -> Result<Result<Vec<String>, String>, Error> {
    let fields = query.fields.as_ref().is_some_and(|f| !f.is_empty());
    let given = |v: &Option<String>| v.as_deref().is_some_and(|t| !t.is_empty());
    if given(&query.text) || given(&query.trace) || fields {
        let why =
            "the query searches text, a trace or fields, which Cloud Monitoring does not count";
        return Ok(Err(why.into()));
    }
    // A quoted value JSON.parse would throw on is a term Monitoring cannot count.
    let mapped = |f: &str| monitoring_filter(f).unwrap_or_else(|| Mapped::Unmapped(f.to_owned()));
    let env = q::env_of(gcp, query.env.as_deref())?;
    let envs = q::envs(gcp);
    let env_filter = env.as_ref().and_then(|env| envs[env].as_str());
    let env_filter = env_filter.unwrap_or_default();
    if let Mapped::Unmapped(term) = mapped(env_filter) {
        let env = env.unwrap_or_default();
        let why = format!("{term} in the env {env}'s filter cannot be counted by Cloud Monitoring");
        return Ok(Err(why));
    }
    let own = query.filter.as_deref().unwrap_or_default();
    if let Mapped::Unmapped(term) = mapped(own) {
        return Ok(Err(format!("{term} cannot be counted by Cloud Monitoring")));
    }
    let names = names.unwrap_or_default();
    if let Some(label) = gcp["service"]
        .as_str()
        .filter(|s| !s.is_empty() && !names.is_empty())
    {
        let why = format!("services are named by {label}, a label Cloud Monitoring does not keep");
        return Ok(Err(why));
    }
    let quoted: Vec<String> = names.iter().map(|n| q::quoted(n)).collect();
    let mut parts = vec![env_filter.to_owned(), own.to_owned()];
    if !names.is_empty() {
        let each = SERVICE_LABELS.map(|(path, _, _)| format!("{path}=({})", quoted.join(" OR ")));
        parts.push(each.join(" OR "));
    }
    if let Some(severity) = &query.severity {
        parts.push(format!("severity>={severity}"));
    }
    if !query.all {
        parts.push(noise::own_services_counted());
    }
    parts.retain(|part| !part.is_empty());
    let whole: Vec<String> = parts.iter().map(|part| format!("({part})")).collect();
    let filters = match mapped(&whole.join(" AND ")) {
        Mapped::Filters(filters) => filters,
        Mapped::Unmapped(_) => {
            let why = "the filter takes more than Cloud Monitoring can count at once";
            return Ok(Err(why.into()));
        }
    };
    let metric = format!("metric.type = \"{METRIC}\"");
    let of_metric = |filter: &String| match filter.is_empty() {
        true => metric.clone(),
        false => format!("{metric} AND {filter}"),
    };
    Ok(Ok(filters.iter().map(of_metric).collect()))
}

/// `cloudVolume`.
pub(crate) fn volume(gcp: &Value, query: &Query) -> Result<Value, Error> {
    let now = crate::shared::state::now_ms();
    let start = since::since_time(query.since.as_deref().unwrap_or("1h"), now)?;
    // since_time's ISO time always parses.
    let from = since::date_parse(&start).unwrap_or_default();
    let range = ((now - from) as f64 / 1000.0).round().max(60.0);
    let step = STEPS
        .iter()
        .copied()
        .find(|s| range / *s as f64 <= 60.0)
        .unwrap_or(10_800);
    let picked = q::services_by_project(gcp, query.services.as_deref())?;
    let projects: Vec<String> = q::cloud_filters(gcp, query, now)?.keys().cloned().collect();
    let mut filters = Vec::new();
    for p in &projects {
        match filter_for(gcp, query, q::picked_in(&picked, p))? {
            Ok(f) => filters.push(f),
            Err(why) => return Ok(not_counted(&why, Vec::new())),
        }
    }
    let token = crate::logs::cloud::google::access_token()?;
    let end = crate::shared::state::iso(now);
    let step_text = format!("{step}s");
    let read = q::each_project(&projects, |project| {
        // each_project reads the projects it is given: `project` is one of them.
        let at = projects
            .iter()
            .position(|p| p == project)
            .unwrap_or_default();
        let read = |filter: &String| {
            let mut params = vec![
                ("filter", filter.as_str()),
                ("interval.startTime", start.as_str()),
                ("interval.endTime", end.as_str()),
                ("aggregation.alignmentPeriod", step_text.as_str()),
                ("aggregation.perSeriesAligner", "ALIGN_DELTA"),
                ("aggregation.crossSeriesReducer", "REDUCE_SUM"),
            ];
            let groups = [
                "metric.label.severity",
                "resource.type",
                "resource.label.container_name",
                "resource.label.service_name",
                "resource.label.module_id",
            ];
            params.extend(groups.iter().map(|g| ("aggregation.groupByFields", *g)));
            let url = format!(
                "https://monitoring.googleapis.com/v3/projects/{}/timeSeries?{}",
                crate::shared::net::http::encode_uri_component(project),
                crate::logs::cloud::google::search_params(&params)
            );
            crate::logs::cloud::google::get(project, &url, Some(&token))
        };
        let read = at_once(filters[at].iter(), read);
        // Their counts add up, so one that is missing is a failure, not a smaller count.
        if read.len() < filters[at].len() {
            return Err(("internal", "a count's read failed".into(), None));
        }
        read.into_iter().collect::<Result<Vec<_>, _>>()
    });
    let (done, warnings) = read?;
    if done.is_empty() {
        let why = warnings
            .first()
            .and_then(|w| w["message"].as_str())
            .unwrap_or("Cloud Monitoring answered nothing")
            .to_owned();
        return Ok(not_counted(&why, warnings));
    }
    let mut by_severity: Vec<(String, f64)> = Vec::new();
    let mut by_service: Vec<(String, Value)> = Vec::new();
    let mut by_time: Vec<(String, f64, f64)> = Vec::new();
    let error_rank = severity_rank("ERROR");
    for (project, bodies) in &done {
        // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
        let series = bodies
            .iter()
            .filter_map(|body| body["timeSeries"].as_array())
            .flatten();
        for s in series {
            let severity = match s
                .get("metric")
                .and_then(|m| m.get("labels"))
                .and_then(|l| l.get("severity"))
            {
                None | Some(Value::Null) => "DEFAULT".to_owned(),
                Some(Value::String(v)) => v.clone(),
                // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
                Some(_) => "DEFAULT".to_owned(),
            };
            let rtype = s.get("resource").and_then(|r| r.get("type"));
            // Monitoring cannot leave a resource type out itself.
            if !query.all && rtype.and_then(Value::as_str).is_some_and(noise::is_noisy) {
                continue;
            }
            let kind = SERVICE_LABELS
                .iter()
                .find(|l| rtype.and_then(Value::as_str) == Some(l.1));
            let name = kind.and_then(|k| {
                let label = k.0.trim_start_matches("resource.labels.");
                s.get("resource")?.get("labels")?.get(label).cloned()
            });
            let name = match name {
                None | Some(Value::Null) => None,
                Some(Value::String(n)) if n.is_empty() => None,
                Some(Value::String(n)) => Some(n),
                // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
                Some(_) => None,
            };
            let points = match s.get("points").filter(|v| !v.is_null()) {
                None => Vec::new(),
                Some(Value::Array(p)) => p.clone(),
                // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
                Some(_) => Vec::new(),
            };
            for point in &points {
                // `Number(x ?? 0)`: a count that is no number is NaN, and adds as NaN.
                let count = crate::logs::cloud::google::count(
                    point.get("value").and_then(|v| v.get("int64Value")),
                )
                .unwrap_or(f64::NAN);
                if count == 0.0 {
                    continue;
                }
                add(&mut by_severity, &severity, count);
                if let (Some(kind), Some(name)) = (kind, &name) {
                    let key = format!("{project}/{name}");
                    let at = match by_service.iter().position(|(k, _)| *k == key) {
                        Some(at) => at,
                        None => {
                            let row = json!({"project": project, "name": name, "kind": kind.2, "count": 0, "severities": {}});
                            by_service.push((key.clone(), row));
                            by_service.len() - 1
                        }
                    };
                    let row = &mut by_service[at].1;
                    let was = row["count"].as_f64().unwrap_or(f64::NAN);
                    row["count"] = crate::shared::formats::js_json::number(was + count);
                    let was = row["severities"][&severity].as_f64().unwrap_or(0.0);
                    row["severities"][&severity] =
                        crate::shared::formats::js_json::number(was + count);
                }
                let at = match point.get("interval").and_then(|i| i.get("startTime")) {
                    None | Some(Value::Null) => String::new(),
                    Some(Value::String(t)) => t.clone(),
                    // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
                    Some(_) => String::new(),
                };
                let errors = if severity_rank(&severity) <= error_rank {
                    count
                } else {
                    0.0
                };
                match by_time.iter_mut().find(|(t, _, _)| *t == at) {
                    Some(bucket) => {
                        bucket.1 += count;
                        bucket.2 += errors;
                    }
                    None => by_time.push((at, count, errors)),
                }
            }
        }
    }
    let mut severities: Vec<(String, f64)> = by_severity;
    severities.sort_by_key(|(s, _)| severity_rank(s));
    let severities: Vec<Value> = severities
        .iter()
        .map(|(s, c)| json!({"severity": s, "count": crate::shared::formats::js_json::number(*c)}))
        .collect();
    by_time.sort_by(|a, b| crate::shared::text::collate::locale_cmp(&a.0, &b.0));
    let series: Vec<Value> = by_time
        .iter()
        .map(|(t, c, e)| json!({"start": t, "count": crate::shared::formats::js_json::number(*c), "errors": crate::shared::formats::js_json::number(*e)}))
        .collect();
    let mut out = Map::new();
    out.insert("counted".into(), json!(true));
    out.insert("severities".into(), json!(severities));
    if !gcp["service"].as_str().is_some_and(|s| !s.is_empty()) {
        let mut services: Vec<Value> = by_service.into_iter().map(|(_, v)| v).collect();
        services.sort_by(|a, b| {
            let c = |v: &Value| v["count"].as_f64().unwrap_or(0.0);
            c(b).partial_cmp(&c(a)).unwrap_or(std::cmp::Ordering::Equal)
        });
        out.insert("services".into(), json!(services));
    }
    out.insert("series".into(), json!(series));
    out.insert("stepMs".into(), json!(step * 1000));
    out.insert("warnings".into(), json!(warnings));
    Ok(Value::Object(out))
}

fn add(list: &mut Vec<(String, f64)>, key: &str, count: f64) {
    match list.iter_mut().find(|(k, _)| k == key) {
        Some(entry) => entry.1 += count,
        None => list.push((key.to_owned(), count)),
    }
}
