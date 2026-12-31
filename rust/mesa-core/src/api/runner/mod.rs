//! Replay in row-major order. Only structural coordinates and check outcomes leave the run.
mod access;
mod dataset;
mod load;
mod pass;
mod plan;
pub(super) mod report;
mod step;

use crate::agents::ask::{self, Named, Scope};
use crate::api::Pair;
use crate::cli::{
    dispatch::Call,
    output::{Failure, say_data},
};
use access::Access;
use pass::Pass;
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
    let rows = pass::rows(plan.dataset.take())?;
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
    variables.append(&mut plan.variables);
    let access = Access {
        once: std::mem::take(&mut plan.once)
            .into_iter()
            .filter(|v| v.enabled)
            .collect(),
        connection: std::mem::take(&mut plan.connection),
    };
    if !access.once.is_empty() && access.connection.origin.is_none() {
        return Err(Failure::usage(
            "Supply connection.origin with once. Private values go to that origin only.",
        ));
    }
    let mut captured: Vec<&str> = vec![];
    for (index, request) in &steps {
        let path = format!("/collection/requests/{index}");
        let mut names = vec![];
        if plan.captures.contains_key(&request.id) {
            names.push("previous");
        }
        for binding in request.runner_hooks.captures() {
            if binding.name == "previous" && !plan.captures.is_empty() {
                return Err(Failure::usage(format!(
                    "{path} - The name previous is reserved for step captures."
                )));
            }
            names.push(&binding.name);
        }
        captured.extend(
            request
                .runner_hooks
                .sets
                .iter()
                .map(|set| set.name.as_str()),
        );
        for (row, data) in &rows {
            if let Some(reason) = stop_reason() {
                return Ok(finish(call, reason, planned, 0, vec![]));
            }
            let mapped = step::mapped_input(request, data).map_err(|_| {
                Failure::usage(format!(
                    "{path} - Missing mapped column in row {}. Nothing sent.",
                    row
                ))
            })?;
            let inputs: Vec<Pair> = variables
                .iter()
                .chain(data)
                .chain(&mapped)
                .cloned()
                .collect();
            access.preflight(request, &inputs, &captured, &path, *row)?;
            if plan.load.is_some() {
                load::local(request, &access.known(&inputs, &captured), &path)?;
            }
        }
        captured.append(&mut names);
    }
    // A capture replaces a saved variable, as in Postman. Anything else of its name is a mistake.
    if rows
        .iter()
        .flat_map(|(_, data)| data)
        .chain(&access.once)
        .any(|p| captured.contains(&p.key.trim()))
        || captured.contains(&"previous")
            && variables
                .iter()
                .any(|p| p.enabled && p.key.trim() == "previous")
        || steps
            .iter()
            .filter_map(|(_, r)| r.runner_hooks.input.as_ref())
            .any(|b| captured.contains(&b.name.as_str()))
    {
        return Err(Failure::usage(
            "A capture name conflicts with a private value, column or input mapping.",
        ));
    }
    if plan.load.is_some() && plan.retry.is_some() {
        return Err(Failure::usage("Use load or retry, not both."));
    }
    let mut pass = Pass {
        steps,
        rows,
        variables,
        access,
        captures: plan.captures,
        bail: plan.bail,
        only: None,
    };
    if let Some(steps) = &plan.retry {
        pass.retry(steps)?;
    }
    pass.targets()?;
    let planned = pass.planned();
    if let Some(load) = plan.load {
        let report = load::run(&load, &pass, &stop_reason)?;
        let summary = format!(
            "Load run {}. {} requests, {} failed.",
            report["state"].as_str().unwrap_or_default(),
            report["planned"],
            report["failed"]
        );
        let code = code(report["state"].as_str().unwrap_or_default());
        let _ = say_data(call.json, &report, &summary);
        return Ok(code);
    }
    let mut results = Vec::new();
    let state = pass.run(&stop_reason, &mut |result| results.push(result));
    let failed = results.iter().filter(|r| r["passed"] != true).count();
    // Rules change the number of steps. A run that stopped early still has at least one left.
    let planned = match state {
        _ if !pass.routed() => planned,
        "passed" | "failed" => results.len(),
        _ => planned.max(results.len() + 1),
    };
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
    code(state)
}

fn code(state: &str) -> ExitCode {
    ExitCode::from(match state {
        "passed" => 0,
        "cancelled" => 130,
        "timeout" => 9,
        _ => 1,
    })
}
