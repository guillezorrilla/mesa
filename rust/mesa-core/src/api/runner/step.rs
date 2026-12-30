//! A capture lasts one step. The report is an allowlist, never a serialized exchange.
use super::dataset;
use crate::api::{Check, Pair, Request, Response, transport};
use serde_json::{Value, json};

pub(super) fn report(
    request: &Request,
    response: Result<Response, String>,
    stopped: Option<&str>,
    capture: Option<&str>,
) -> (Value, Option<String>) {
    let (Ok(mut response), None) = (response, stopped) else {
        return (
            json!({"passed": false, "error": stopped.unwrap_or("request"), "outcomes":[]}),
            None,
        );
    };
    for (outcome, check) in response.outcomes.iter_mut().zip(&request.checks) {
        if matches!(check, Check::JsonPointer(_)) {
            outcome.label = "JSON contains path".into();
        }
    }
    let passed = response.outcomes.iter().all(|outcome| outcome.passed);
    let mut result = json!({
        "status": response.status, "elapsedMs": response.elapsed_ms, "bytes": response.bytes,
        "outcomes": response.outcomes, "passed": passed,
    });
    let mut previous = None;
    if passed && let Some(pointer) = capture {
        previous = serde_json::from_str::<Value>(&response.body)
            .ok()
            .and_then(|body| dataset::scalar(body.pointer(pointer)?))
            .filter(|value| value.len() <= 65536 && value != "[redacted]");
        if previous.is_none() {
            result["passed"] = json!(false);
            result["error"] = json!("capture");
        }
    }
    (result, previous)
}

pub(super) fn send(
    request: &Request,
    variables: &mut Vec<Pair>,
    previous: Option<String>,
    stopped: &dyn Fn() -> bool,
) -> Result<Response, String> {
    let Some(value) = previous else {
        return transport::send_until(request, variables, stopped);
    };
    // A response can fill a path or a header, but cannot choose where credentials go.
    variables.push(dataset::variable("previous", "placeholder".into()));
    let expected = transport::origin(request, variables);
    variables.pop();
    variables.push(dataset::variable("previous", value));
    let response = match (expected, transport::origin(request, variables)) {
        (Ok(a), Ok(b)) if a == b => transport::send_until(request, variables, stopped),
        _ => Err("Invalid chained request.".into()),
    };
    variables.pop();
    response
}
