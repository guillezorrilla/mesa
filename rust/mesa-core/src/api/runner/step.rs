//! A capture lasts one step. The report is an allowlist, never a serialized exchange.
use super::dataset;
use crate::api::{Check, Pair, Request, Response, transport};
use serde_json::{Value, json};

pub(super) fn report(
    request: &Request,
    response: Result<Response, String>,
    stopped: Option<&str>,
    capture: Option<&str>,
) -> (Value, Option<Pair>) {
    let Ok(response) = response else {
        return (
            json!({"passed": false, "error": stopped.unwrap_or("request"), "outcomes":[]}),
            None,
        );
    };
    // Only numeric status and time labels are safe. Never copy expected/actual or paths to CI.
    let outcomes: Vec<_> = response
        .outcomes
        .iter()
        .zip(&request.checks)
        .map(|(outcome, check)| {
            let label = match check {
                Check::Status(_) | Check::WithinMs(_) => outcome.label.as_str(),
                Check::JsonPointer(_) => "JSON contains path",
                Check::Header { .. } => "Header check",
                Check::JsonType { .. } => "JSON type",
                Check::JsonEquals { .. } => "JSON value",
            };
            json!({"label": label, "passed": outcome.passed})
        })
        .collect();
    let passed = response.outcomes.iter().all(|outcome| outcome.passed);
    let mut result = json!({
        "status": response.status, "elapsedMs": response.elapsed_ms, "bytes": response.bytes,
        "outcomes": outcomes, "passed": passed,
    });
    if request.runner_hooks.show_status {
        result["statusView"] = json!(true);
    }
    if let Some(reason) = stopped {
        result["passed"] = json!(false);
        result["error"] = json!(reason);
        return (result, None);
    }
    if request.runner_hooks.wait_ms > 0 {
        result["waitMs"] = json!(request.runner_hooks.wait_ms);
    }
    let output = request.runner_hooks.output.as_ref();
    let path = output.map(|b| format!("/{}", b.source.replace('.', "/")));
    let capture = path.as_deref().or(capture);
    let mut previous = None;
    if passed && let Some(pointer) = capture {
        previous = serde_json::from_str::<Value>(&response.body)
            .ok()
            .and_then(|body| dataset::scalar(body.pointer(pointer)?))
            .filter(|value| value.len() <= 65536 && value != "[redacted]")
            .map(|value| dataset::variable(output.map_or("previous", |b| &b.name), value));
        if previous.is_none() {
            result["passed"] = json!(false);
            result["error"] = json!("capture");
        }
    }
    (result, previous)
}

pub(super) fn mapped_input(request: &Request, row: &[Pair]) -> Result<Option<Pair>, &'static str> {
    let Some(input) = &request.runner_hooks.input else {
        return Ok(None);
    };
    let value = row
        .iter()
        .find(|v| v.key == input.source)
        .ok_or("Missing dataset column.")?;
    Ok(Some(dataset::variable(&input.name, value.value.clone())))
}

pub(super) fn send(
    request: &Request,
    variables: &mut Vec<Pair>,
    data_start: usize,
    previous: Option<Pair>,
    stopped: &dyn Fn() -> bool,
) -> Result<Response, String> {
    let initial = variables.len();
    variables.extend(mapped_input(request, &variables[data_start..])?);
    if let Some(pair) = previous {
        variables.push(pair);
    }
    // A mapped value can fill a field but must not select the destination.
    let allowed = if variables.len() == initial {
        true
    } else {
        let actual = transport::origin(request, variables);
        let count = variables.len();
        for i in initial..count {
            let placeholder = dataset::variable(&variables[i].key, "placeholder".into());
            variables.push(placeholder);
        }
        let expected = transport::origin(request, variables);
        variables.truncate(count);
        matches!((actual, expected), (Ok(a), Ok(b)) if a == b)
    };
    let response = if allowed {
        transport::send_until(request, variables, stopped)
    } else {
        Err("Invalid chained request.".into())
    };
    variables.truncate(initial);
    if response.is_ok() && request.runner_hooks.wait_ms > 0 {
        use std::time::{Duration, Instant};
        let end = Instant::now() + Duration::from_millis(request.runner_hooks.wait_ms.into());
        while Instant::now() < end && !stopped() {
            std::thread::sleep(
                end.saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(10)),
            );
        }
    }
    response
}
