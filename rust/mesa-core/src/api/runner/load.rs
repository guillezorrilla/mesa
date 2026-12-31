//! Repeat a pass from several users for a set time, against this machine only.
use super::{access, pass::Pass};
use crate::api::{Pair, Request};
use crate::cli::output::Failure;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Load {
    users: usize,
    duration_ms: u64,
    /// Without a limit, one failed request fails the run.
    #[serde(default)]
    max_failed_percent: f64,
    max_p95_ms: Option<u64>,
}

struct Sample {
    index: usize,
    ms: Option<u64>,
    /// Why it failed, in words that hold nothing from the exchange.
    failure: Option<String>,
}

/// Load on a server someone else runs is not Mesa's to create.
pub(super) fn local(request: &Request, variables: &[Pair], path: &str) -> Result<(), Failure> {
    let host = access::origin(request, variables)
        .and_then(|origin| url::Url::parse(&origin).ok())
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default();
    let ip = host.trim_matches(['[', ']']).parse::<IpAddr>();
    if host == "localhost" || ip.is_ok_and(|ip| ip.is_loopback()) {
        return Ok(());
    }
    Err(Failure::usage(format!(
        "{path} - A load run sends to localhost or a loopback IP only. Nothing sent."
    )))
}

fn sample(result: &Value) -> Sample {
    let failure = (result["passed"] != true).then(|| {
        if let Some(error) = result["error"].as_str() {
            error.to_owned()
        } else {
            format!("HTTP {} failed a check", result["status"])
        }
    });
    Sample {
        index: result["requestIndex"].as_u64().unwrap_or_default() as usize,
        ms: result["elapsedMs"].as_u64(),
        failure,
    }
}

/// The nearest-rank percentile of sorted times.
fn percentile(sorted: &[u64], percent: usize) -> Option<u64> {
    let rank = (sorted.len() * percent).div_ceil(100);
    sorted.get(rank.saturating_sub(1)).copied()
}

fn figures<'a>(samples: impl Iterator<Item = &'a Sample> + Clone) -> Value {
    let mut times: Vec<u64> = samples.clone().filter_map(|s| s.ms).collect();
    times.sort_unstable();
    json!({
        "requests": samples.clone().count(),
        "failed": samples.filter(|s| s.failure.is_some()).count(),
        "p50Ms": percentile(&times, 50),
        "p95Ms": percentile(&times, 95),
        "p99Ms": percentile(&times, 99),
        "maxMs": times.last(),
    })
}

pub(super) fn run(
    load: &Load,
    pass: &Pass,
    stop_reason: &(dyn Fn() -> Option<&'static str> + Sync),
) -> Result<Value, Failure> {
    if !(1..=20).contains(&load.users)
        || !(100..=60_000).contains(&load.duration_ms)
        || !(0.0..=100.0).contains(&load.max_failed_percent)
    {
        return Err(Failure::usage(
            "Use 1 to 20 users for 100 to 60000 ms, and a failure limit of 0 to 100 percent.",
        ));
    }
    let samples = Mutex::new(Vec::new());
    let unfinished = Mutex::new(Vec::<u64>::new());
    let started = Instant::now();
    let over = || started.elapsed() >= Duration::from_millis(load.duration_ms);
    let stop = || stop_reason().or_else(|| over().then_some("finished"));
    std::thread::scope(|scope| {
        for _ in 0..load.users {
            scope.spawn(|| {
                let mut last = Instant::now();
                while stop().is_none() {
                    pass.run(&stop, &mut |result| {
                        if result["skipped"] == true {
                            last = Instant::now();
                            std::thread::sleep(Duration::from_millis(1));
                            return;
                        }
                        let answered = !result["status"].is_null();
                        if result["error"] != "finished" {
                            samples.lock().unwrap().push(sample(&result));
                            if !answered {
                                // Nothing may have been sent, so do not repeat it at full speed.
                                std::thread::sleep(Duration::from_millis(10));
                            }
                        } else if !answered {
                            let waited = last.elapsed().as_millis() as u64;
                            unfinished.lock().unwrap().push(waited);
                        }
                        last = Instant::now();
                    });
                }
            });
        }
    });
    let elapsed = started.elapsed().as_secs_f64();
    let samples = samples.into_inner().unwrap();
    let mut all = figures(samples.iter());
    let requests: Vec<Value> = pass
        .steps
        .iter()
        .map(|(index, _)| {
            let mut one = figures(samples.iter().filter(|s| s.index == *index));
            one["requestIndex"] = json!(index);
            one
        })
        .collect();
    let mut failures = BTreeMap::<&str, usize>::new();
    for failure in samples.iter().filter_map(|s| s.failure.as_deref()) {
        *failures.entry(failure).or_default() += 1;
    }
    let failed = samples.iter().filter(|s| s.failure.is_some()).count();
    let percent = 100.0 * failed as f64 / samples.len().max(1) as f64;
    let mut broken = vec![];
    if samples.is_empty() {
        broken.push("No request finished in time".to_owned());
    }
    if percent > load.max_failed_percent {
        broken.push(format!("More than {}% failed", load.max_failed_percent));
    }
    if let Some(limit) = load.max_p95_ms
        && all["p95Ms"].as_u64().is_some_and(|ms| ms > limit)
    {
        broken.push(format!("p95 above {limit} ms"));
    }
    // A server that stopped answering leaves no failure behind, only requests that never end.
    let unfinished = unfinished.into_inner().unwrap();
    let patience = load
        .max_p95_ms
        .unwrap_or_else(|| (2 * all["maxMs"].as_u64().unwrap_or_default()).max(1000));
    let stuck = unfinished.iter().filter(|ms| **ms > patience).count();
    if stuck > 0 {
        broken.push(format!("{stuck} unanswered after {patience} ms"));
    }
    let state = match stop_reason() {
        Some(reason) => reason,
        None if broken.is_empty() => "passed",
        None => "failed",
    };
    all["unfinished"] = json!(unfinished.len());
    all["users"] = json!(load.users);
    all["elapsedMs"] = json!((elapsed * 1000.0) as u64);
    all["perSecond"] = json!((samples.len() as f64 / elapsed * 10.0).round() / 10.0);
    all["byRequest"] = json!(requests);
    all["failures"] = json!(failures);
    all["broken"] = json!(broken);
    Ok(json!({
        "state":state, "planned":samples.len(), "failed":failed, "steps":[], "load":all,
    }))
}
