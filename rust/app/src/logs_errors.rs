//! Errors mode (logs/errors.ts): `logs errors samples`, a few recent events of an Error Reporting
//! group, their stacks whole.

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cloud_query as q;
use crate::dispatch::Call;

pub const API: &str = "https://clouderrorreporting.googleapis.com/v1beta1/projects";

/// `period`: Error Reporting's fixed period that covers `ms`.
pub fn period(ms: i64) -> &'static str {
    let hours = ms as f64 / 3_600_000.0;
    if hours <= 1.0 {
        "PERIOD_1_HOUR"
    } else if hours <= 6.0 {
        "PERIOD_6_HOURS"
    } else if hours <= 24.0 {
        "PERIOD_1_DAY"
    } else if hours <= 24.0 * 7.0 {
        "PERIOD_1_WEEK"
    } else {
        "PERIOD_30_DAYS"
    }
}

/// `errorSamples` behind the service's checks: the project configured, an agent's read past the
/// prod gate, its events masked for an agent.
pub fn samples(call: &Call) -> Option<ExitCode> {
    let (project, id) = (call.one("project")?, call.one("group")?);
    let (config, gcp) = match crate::logs_cloud::configured(call, &[project])? {
        Ok(found) => found,
        Err(code) => return Some(code),
    };
    let caller = crate::cloud_agent::caller(call)?;
    if caller.in_window {
        let filters: Map<String, Value> =
            [(project.to_owned(), json!(project))].into_iter().collect();
        let prod = crate::cloud_agent::reads_prod(&gcp, Some(q::ALL_ENVS));
        if let Err(code) = crate::cloud_agent::prod_gate(call, &config, &filters, prod) {
            return Some(code);
        }
    }
    let now = crate::state::now_ms();
    let from = match q::since_time(call.values.value("since").unwrap_or("1d"), now)? {
        Ok(at) => q::date_parse(&at)??,
        Err(e) => return Some(q::fail(call, e)),
    };
    let url = format!(
        "{API}/{}/events?groupId={}&timeRange.period={}&pageSize=10",
        crate::http::encode_uri_component(project),
        crate::http::encode_uri_component(id),
        period(crate::state::now_ms() - from)
    );
    let body = match crate::google::get(project, &url, None)? {
        Ok(body) => body,
        Err(e) => return Some(q::fail(call, e)),
    };
    let events = match body
        .as_object()?
        .get("errorEvents")
        .filter(|v| !v.is_null())
    {
        None => Vec::new(),
        Some(Value::Array(events)) => events.clone(),
        Some(_) => return None,
    };
    let mask = crate::cloud_agent::masks(&caller, &config);
    let mut out = Vec::new();
    let mut text = Vec::new();
    for event in &events {
        let field = |k: &str| event.get(k).filter(|v| !v.is_null()).cloned();
        let time = field("eventTime").unwrap_or(json!(""));
        let service = event
            .get("serviceContext")
            .and_then(|c| c.get("service"))
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(Value::Null);
        let mut message = field("message").unwrap_or(json!(""));
        if mask {
            message = json!(crate::cloud_agent::mask_text(message.as_str()?));
        }
        text.push(format!(
            "{}\n{}",
            q::js_string(&time)?,
            q::js_string(&message)?
        ));
        out.push(json!({"time": time, "service": service, "message": message}));
    }
    let data = json!({"events": out});
    Some(crate::output::say_data(
        call.json,
        &data,
        &text.join("\n\n"),
    ))
}
