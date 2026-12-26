//! `logs counts` (logs/metrics.ts `metricCounts`): a log-based metric's count per 5 minutes across
//! the GCP projects a view spans, from Cloud Monitoring, summed by time.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::usage_error;
use crate::logs::cloud::gcloud::Error;
use crate::logs::cloud::query as q;
use crate::logs::cloud::since;

pub fn answer(call: &Call) -> Option<ExitCode> {
    let projects: Vec<String> = call
        .values
        .values("project")
        .into_iter()
        .map(str::to_owned)
        .collect();
    if projects.is_empty() {
        return Some(usage_error(
            call.json,
            "name the metric's GCP project: --project <id>",
        ));
    }
    let metric = call.flag("metric");
    let since = call.values.value("since").unwrap_or("1h");
    let named: Vec<&str> = projects.iter().map(String::as_str).collect();
    let config = match crate::logs::cloud::configured(call, &named) {
        Ok((config, _)) => config,
        Err(code) => return Some(code),
    };
    let caller = match crate::logs::cloud::agent::caller_read(call) {
        Ok(caller) => caller,
        Err(failure) => return Some(failure.answer(call.json)),
    };
    if caller.in_window {
        let filters = crate::logs::cloud::config::js_object(
            projects
                .iter()
                .map(|p| (p.clone(), json!(format!("{p} {metric}"))))
                .collect(),
        );
        if let Err(code) = crate::logs::cloud::agent::prod_gate(call, &config, &filters, false) {
            return Some(code);
        }
    }
    let read = q::each_project(&projects, |project| project_counts(project, metric, since));
    let (done, warnings) = match read {
        Ok(read) => read,
        Err(e) => return Some(q::fail(call, e)),
    };
    let mut sums: Vec<(String, f64)> = Vec::new();
    for (_, points) in done {
        for (start, count) in points {
            match sums.iter_mut().find(|(s, _)| *s == start) {
                Some(sum) => sum.1 += count,
                None => sums.push((start, count)),
            }
        }
    }
    by_start(&mut sums);
    let counts: Vec<Value> = sums
        .iter()
        .map(|(start, count)| json!({"start": start, "count": crate::shared::formats::js_json::number(*count)}))
        .collect();
    let mut text: Vec<String> = warnings
        .iter()
        .map(|w| format!("warning: {}", w["message"].as_str().unwrap_or_default()))
        .collect();
    for (start, count) in &sums {
        text.push(format!(
            "{start} {}",
            cli_help::js::number_to_string(*count)
        ));
    }
    let data = json!({"counts": counts, "warnings": warnings});
    Some(crate::cli::output::say_data(
        call.json,
        &data,
        &text.join("\n"),
    ))
}

/// `sort((a, b) => a.start.localeCompare(b.start))`.
fn by_start(points: &mut [(String, f64)]) {
    points.sort_by(|a, b| crate::shared::text::collate::locale_cmp(&a.0, &b.0));
}

/// `projectCounts`: one project's counts of `metric` per 5 minutes since `since`.
fn project_counts(project: &str, metric: &str, since: &str) -> Result<Vec<(String, f64)>, Error> {
    let now = crate::shared::state::now_ms();
    let end = crate::shared::state::iso(now);
    let start = since::since_time(since, now)?;
    let filter = format!(
        "metric.type={}",
        q::quoted(&format!("logging.googleapis.com/user/{metric}"))
    );
    let params = crate::logs::cloud::google::search_params(&[
        ("filter", &filter),
        ("interval.startTime", &start),
        ("interval.endTime", &end),
        ("aggregation.alignmentPeriod", "300s"),
        ("aggregation.perSeriesAligner", "ALIGN_DELTA"),
        ("aggregation.crossSeriesReducer", "REDUCE_SUM"),
    ]);
    let url = format!(
        "https://monitoring.googleapis.com/v3/projects/{}/timeSeries?{params}",
        crate::shared::net::http::encode_uri_component(project)
    );
    let body = crate::logs::cloud::google::get(project, &url, None)?;
    let points = match body.get("timeSeries").filter(|v| !v.is_null()) {
        None => Vec::new(),
        Some(Value::Array(series)) => match series.first().and_then(|s| s.get("points")) {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(points)) => points.clone(),
            // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
            Some(_) => Vec::new(),
        },
        // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
        Some(_) => Vec::new(),
    };
    let mut out = Vec::new();
    for point in &points {
        let interval = point.get("interval");
        let at = |k: &str| interval.and_then(|i| i.get(k)).filter(|v| !v.is_null());
        let start = match at("startTime").or_else(|| at("endTime")) {
            None => String::new(),
            Some(Value::String(s)) => s.clone(),
            // A shape Google does not send reads as none, as JS's `?? []` would pass it on.
            Some(_) => String::new(),
        };
        let value = point.get("value");
        let pick = |k: &str| value.and_then(|v| v.get(k)).filter(|v| !v.is_null());
        // `Number(x ?? 0)`: a count that is no number is NaN, and adds as NaN.
        let count =
            crate::logs::cloud::google::count(pick("int64Value").or_else(|| pick("doubleValue")))
                .unwrap_or(f64::NAN);
        out.push((start, count));
    }
    by_start(&mut out);
    Ok(out)
}
