//! A `previous` capture lasts one step. The report is an allowlist, never a serialized exchange.
use super::{access::Taken, dataset};
use crate::api::checks::{self, Source};
use crate::api::{Binding, Check, Pair, Request, Response, SendInput, transport};
use serde_json::{Value, json};

fn label(check: &Check, shown: &str) -> String {
    match check {
        Check::Status(_) | Check::WithinMs(_) | Check::StatusIn(_) => shown.into(),
        Check::BodyContains(_) => "Body contains text".into(),
        Check::JsonPointer(_) => "JSON contains path".into(),
        Check::Header { .. } | Check::HeaderContains { .. } | Check::HeaderMatches { .. } => {
            "Header check".into()
        }
        Check::JsonType { .. } => "JSON type".into(),
        Check::JsonEquals { .. } => "JSON value".into(),
        Check::JsonContains { .. } => "JSON contains value".into(),
        Check::JsonMatches { .. } => "JSON text pattern".into(),
        Check::JsonSchema { .. } => "JSON schema".into(),
        Check::JsonCompare { length: true, .. } => "JSON length".into(),
        Check::JsonCompare { .. } => "JSON comparison".into(),
        Check::Not(inner) => format!(
            "Not: {}",
            label(inner, shown.strip_prefix("Not: ").unwrap_or_default())
        ),
    }
}

pub(super) fn report(
    request: &Request,
    response: Received,
    stopped: Option<&str>,
    capture: Option<&str>,
) -> (Value, Option<Pair>, Vec<Taken>) {
    let Ok((response, taken)) = response else {
        return (
            json!({"passed": false, "error": stopped.unwrap_or("request"), "outcomes":[]}),
            None,
            vec![],
        );
    };
    // Only numeric status and time labels are safe. Never copy expected/actual or paths to CI.
    let outcomes: Vec<_> = response
        .outcomes
        .iter()
        .zip(&request.checks)
        .map(|(outcome, check)| {
            json!({"label": label(check, &outcome.label), "passed": outcome.passed})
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
        return (result, None, vec![]);
    }
    if request.runner_hooks.wait_ms > 0 {
        result["waitMs"] = json!(request.runner_hooks.wait_ms);
    }
    if !passed {
        return (result, None, vec![]);
    }
    let previous = capture.map(|pointer| {
        serde_json::from_str::<Value>(&response.body)
            .ok()
            .and_then(|body| dataset::scalar(body.pointer(pointer)?))
            .filter(|value| value.len() <= 65536 && value != "[redacted]")
            .map(|value| dataset::variable("previous", value))
    });
    if matches!(previous, Some(None)) || taken.iter().any(|value| value.value.is_none()) {
        result["passed"] = json!(false);
        result["error"] = json!("capture");
        return (result, None, vec![]);
    }
    (result, previous.flatten(), taken)
}

/// Where the request's rules send the run: to a named request, to the end of the row with an inner
/// None, or on in order.
pub(super) fn jump<'a>(
    request: &'a Request,
    response: &Response,
) -> Result<Option<Option<&'a str>>, &'static str> {
    let mut to = None;
    for rule in &request.runner_hooks.jumps {
        let holds = match &rule.when {
            None => true,
            Some(check) if !check.comparable(response) => return Err("condition"),
            Some(check) => {
                let found = checks::evaluate(std::slice::from_ref(check), response, Source::Live);
                found[0].passed != rule.unless
            }
        };
        if holds {
            to = Some(rule.to.as_deref());
        }
    }
    Ok(to)
}

/// What the request's pre-request step sets, each generated value made anew.
pub(super) fn sets(request: &Request) -> Vec<Taken> {
    let sets = request.runner_hooks.sets.iter();
    sets.map(|set| Taken {
        name: set.name.clone(),
        value: set.made(),
        private: false,
    })
    .collect()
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

pub(super) type Received = Result<(Response, Vec<Taken>), String>;

/// `received` sees the response before anything in it is masked.
pub(super) fn send(
    input: &SendInput,
    stopped: &dyn Fn() -> bool,
    received: &mut dyn FnMut(&Response),
) -> Received {
    let request = &input.request;
    let pointer = |binding: &Binding| format!("/{}", binding.source.replace('.', "/"));
    let mut raw = vec![];
    let response = transport::send_complete(input, stopped, &mut |response| {
        received(response);
        if request.runner_hooks.output.is_none() {
            return;
        }
        let body = serde_json::from_str::<Value>(&response.body).unwrap_or_default();
        raw = request
            .runner_hooks
            .captures()
            .map(|binding| body.pointer(&pointer(binding)).cloned())
            .collect();
    })?;
    let shown = serde_json::from_str::<Value>(&response.body).unwrap_or_default();
    let taken = request
        .runner_hooks
        .captures()
        .zip(raw)
        .map(|(binding, value)| Taken {
            name: binding.name.clone(),
            // What the report would mask stays with the server that sent it.
            private: binding.private() || shown.pointer(&pointer(binding)) != value.as_ref(),
            value: value
                .and_then(|value| dataset::scalar(&value))
                .filter(|value| value.len() <= 65536),
        })
        .collect();
    if request.runner_hooks.wait_ms > 0 {
        use std::time::{Duration, Instant};
        let end = Instant::now() + Duration::from_millis(request.runner_hooks.wait_ms.into());
        while Instant::now() < end && !stopped() {
            std::thread::sleep(
                end.saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(10)),
            );
        }
    }
    Ok((response, taken))
}
