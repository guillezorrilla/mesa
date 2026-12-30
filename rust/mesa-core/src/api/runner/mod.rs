//! Replay in row-major order. Only structural coordinates and check outcomes leave the run.
mod dataset;
mod plan;
mod step;

use crate::agents::ask::{self, Named, Scope};
use crate::cli::{
    dispatch::Call,
    output::{Failure, say_data},
};
use plan::Plan;
use serde::Deserialize;
use serde_json::json;
use std::{
    process::ExitCode,
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Cancel {
    run_id: String,
}

pub(super) fn begin(call: &Call, id: &str) -> Result<Named, Failure> {
    Named::begin(call, Scope::ApiRun, id)
        .map_err(|_| Failure::usage("Use a free runId of 1 to 64 letters, digits or hyphens."))
}

pub(super) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    const LIMIT: usize = 8 << 20;
    let bytes = crate::cli::piped::read_stdin_up_to(LIMIT as u64 + 1)
        .ok_or_else(|| Failure::usage("Pipe UTF-8 input on stdin."))?;
    if bytes.len() > LIMIT {
        return Err(Failure::usage(
            "Limit the run definition and data to 8 MiB.",
        ));
    }
    let input =
        std::str::from_utf8(&bytes).map_err(|_| Failure::usage("Pipe UTF-8 input on stdin."))?;
    if call.name == "api cancel" {
        let cancel: Cancel =
            serde_json::from_str(input).map_err(|_| Failure::usage("Pipe a runId on stdin."))?;
        let cancelled = ask::cancel(call, Scope::ApiRun, &cancel.run_id)
            .map_err(|_| Failure::usage("Cannot cancel this run. Check its runId."))?;
        return Ok(say_data(
            call.json,
            &json!({"cancelled":cancelled}),
            if cancelled {
                "Cancellation requested."
            } else {
                "No active run."
            },
        ));
    }
    let mut plan = Plan::parse(input)?;
    let active = plan
        .run_id
        .as_deref()
        .map(|id| begin(call, id))
        .transpose()?;
    let rows = dataset::rows(plan.dataset.take()).map_err(Failure::usage)?;
    let steps = plan.steps()?;
    let planned = rows.len() * steps.len();
    let limit = plan.timeout_ms.unwrap_or(300_000);
    if planned > 1000 || !(1..=300_000).contains(&limit) {
        return Err(Failure::usage(
            "Use at most 1000 steps and a run timeout of 1 to 300000 ms.",
        ));
    }
    let started = Instant::now();
    let stop_reason = || {
        if active.as_ref().is_some_and(Named::cancelled) {
            Some("cancelled")
        } else if started.elapsed() >= Duration::from_millis(limit) {
            Some("timeout")
        } else {
            None
        }
    };
    let mut variables = plan.collection.variables.clone();
    variables.extend_from_slice(&plan.variables);
    let mut reserved = std::collections::HashSet::new();
    if !plan.captures.is_empty() {
        reserved.insert("previous");
    }
    for (index, request) in &steps {
        if let Some(binding) = &request.runner_hooks.output {
            if binding.name == "previous" && !plan.captures.is_empty() {
                return Err(Failure::usage(format!(
                    "/collection/requests/{index} - The name previous is reserved for step captures."
                )));
            }
            reserved.insert(&binding.name);
        }
        for (row, data) in rows.iter().enumerate() {
            if let Some(reason) = stop_reason() {
                return Ok(finish(call, reason, planned, 0, vec![]));
            }
            let mapped = step::mapped_input(request, data).map_err(|_| {
                Failure::usage(format!(
                    "/collection/requests/{index} - Missing mapped column in row {}. Nothing sent.",
                    row + 1
                ))
            })?;
            let inputs = variables.iter().chain(data).chain(&mapped);
            if !crate::api::transport::public_headers(&request.headers, inputs) {
                return Err(Failure::usage(format!(
                    "/collection/requests/{index} - Use an individual send to confirm credential or unresolved header names in row {}. Nothing sent.",
                    row + 1
                )));
            }
        }
    }
    if variables
        .iter()
        .chain(rows.iter().flatten())
        .any(|p| p.enabled && reserved.contains(p.key.trim()))
        || steps
            .iter()
            .filter_map(|(_, r)| r.runner_hooks.input.as_ref())
            .any(|b| reserved.contains(b.name.as_str()))
    {
        return Err(Failure::usage(
            "A capture name conflicts with a variable, column or input mapping.",
        ));
    }
    let base = variables.len();
    let mut results = Vec::new();
    let mut failed = 0;
    let mut state = "passed";
    'run: for (row, data) in rows.into_iter().enumerate() {
        variables.truncate(base);
        variables.extend(data);
        let mut previous = None;
        for &(index, request) in &steps {
            if let Some(reason) = stop_reason() {
                state = reason;
                break 'run;
            }
            let response = step::send(request, &mut variables, base, previous.take(), &|| {
                stop_reason().is_some()
            });
            let stopped = stop_reason();
            let capture = plan.captures.get(&request.id).map(String::as_str);
            let (mut result, next) = step::report(request, response, stopped, capture);
            previous = next;
            result["row"] = json!(row + 1);
            result["requestIndex"] = json!(index);
            let passed = result["passed"] == true;
            results.push(result);
            if !passed {
                failed += 1;
                if let Some(reason) = stopped {
                    state = reason;
                    break 'run;
                }
                if plan.bail {
                    state = "bailed";
                    break 'run;
                }
                state = "failed";
            }
        }
    }
    Ok(finish(call, state, planned, failed, results))
}

fn finish(
    call: &Call,
    state: &str,
    planned: usize,
    failed: usize,
    results: Vec<serde_json::Value>,
) -> ExitCode {
    let summary = format!(
        "Run {state}. {} of {planned} steps, {failed} failed.",
        results.len()
    );
    let _ = say_data(
        call.json,
        &json!({"state":state, "planned":planned, "failed":failed, "steps":results}),
        &summary,
    );
    ExitCode::from(match state {
        "passed" => 0,
        "cancelled" => 130,
        "timeout" => 9,
        _ => 1,
    })
}
