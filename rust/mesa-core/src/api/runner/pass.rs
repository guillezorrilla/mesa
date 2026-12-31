//! One ordered replay of the chosen steps over the chosen rows, with its own captures.
use super::{
    access::{self, Access, Captures},
    dataset::{self, Dataset},
    step,
};
use crate::api::{Pair, Request, kept::jar};
use crate::cli::output::Failure;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

/// A dataset row and its number in the dataset, from 1.
pub(super) type Row = (usize, Vec<Pair>);

pub(super) struct Pass {
    pub steps: Vec<(usize, Request)>,
    pub rows: Vec<Row>,
    pub variables: Vec<Pair>,
    pub access: Access,
    pub captures: HashMap<String, String>,
    pub bail: bool,
    /// The steps to send, as row and request index. All of them when absent.
    pub only: Option<HashSet<(usize, usize)>>,
}

/// A step of an earlier report, by the names that report uses.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Retry {
    row: usize,
    request_index: usize,
}

pub(super) fn rows(data: Option<Dataset>) -> Result<Vec<Row>, Failure> {
    Ok((1..)
        .zip(dataset::rows(data).map_err(Failure::usage)?)
        .collect())
}

/// Every send and every skip of a run counts, so a loop of requests ends.
const MOST: usize = 1000;

impl Pass {
    /// Whether rules can change which requests run. A retry keeps its own list, less those skipped.
    pub fn routed(&self) -> bool {
        self.only.is_none()
            && self.steps.iter().any(|(_, request)| {
                let hooks = &request.runner_hooks;
                !(hooks.skips.is_empty() && hooks.jumps.is_empty())
            })
    }

    /// The one chosen request a rule names, by its Postman ID or else its name.
    fn place(&self, to: &str) -> Option<usize> {
        let id = crate::shared::hash::sha256(to.trim().as_bytes());
        let only = |fits: &dyn Fn(&Request) -> bool| {
            let mut found = (0..self.steps.len()).filter(|at| fits(&self.steps[*at].1));
            found.next().filter(|_| found.next().is_none())
        };
        only(&|r| r.postman_id.as_ref() == Some(&id)).or_else(|| only(&|r| r.name == to))
    }

    /// Check before the first send that each rule leads to a request of this run.
    pub fn targets(&self) -> Result<(), Failure> {
        for (index, request) in &self.steps {
            let named = request
                .runner_hooks
                .jumps
                .iter()
                .filter_map(|j| j.to.as_ref());
            if named.into_iter().any(|to| self.place(to).is_none()) {
                return Err(Failure::usage(format!(
                    "/collection/requests/{index} - Its next request is not in this run, or two share its name. Nothing sent."
                )));
            }
        }
        Ok(())
    }

    pub fn planned(&self) -> usize {
        let all = self.rows.len() * self.steps.len();
        self.only.as_ref().map_or(all, HashSet::len)
    }

    /// Keep these steps, and the earlier ones of their row that supply a value they read.
    pub fn retry(&mut self, asked: &[Retry]) -> Result<(), Failure> {
        let mut only = HashSet::new();
        for Retry { row, request_index } in asked {
            let place = self.steps.iter().position(|(i, _)| i == request_index);
            let Some(place) = place.filter(|_| (1..=self.rows.len()).contains(row)) else {
                return Err(Failure::usage(
                    "Retry steps by the row and requestIndex of a report of the same run.",
                ));
            };
            let mut open = vec![place];
            while let Some(at) = open.pop() {
                let (index, request) = &self.steps[at];
                if !only.insert((*row, *index)) {
                    continue;
                }
                for (before, (_, other)) in self.steps[..at].iter().enumerate() {
                    let last = before + 1 == at
                        && self.captures.contains_key(&other.id)
                        && access::needs(request, "previous");
                    let supplies = other
                        .runner_hooks
                        .supplies()
                        .any(|name| access::needs(request, name));
                    if last || supplies {
                        open.push(before);
                    }
                }
            }
        }
        if only.is_empty() {
            return Err(Failure::usage("Name at least one step to retry."));
        }
        self.only = Some(only);
        Ok(())
    }

    /// Send every step once. `each` gets its outcome, and the result is the state of the run.
    pub fn run(
        &self,
        stop_reason: &dyn Fn() -> Option<&'static str>,
        each: &mut dyn FnMut(Value),
    ) -> &'static str {
        let mut held = Captures::default();
        // Each pass starts without cookies and forgets its own, so a run repeats.
        let mut cookies = vec![];
        let mut state = "passed";
        let routed = self.routed();
        let mut taken_steps = 0;
        let skipped = |row: usize, index: usize| json!({"row":row,"requestIndex":index,"passed":true,"skipped":true,"outcomes":[]});
        for (row, data) in &self.rows {
            let mut inputs = self.variables.clone();
            inputs.extend_from_slice(data);
            let mut previous = None;
            let mut met = HashSet::new();
            let mut at = 0;
            while let Some((index, request)) = self.steps.get(at) {
                at += 1;
                if self
                    .only
                    .as_ref()
                    .is_some_and(|only| !only.contains(&(*row, *index)))
                {
                    previous = None;
                    continue;
                }
                if let Some(reason) = stop_reason() {
                    return reason;
                }
                met.insert(*index);
                taken_steps += 1;
                if taken_steps > MOST {
                    each(
                        json!({"row":row,"requestIndex":index,"passed":false,"error":"limit","outcomes":[]}),
                    );
                    return "failed";
                }
                held.store(step::sets(request), "");
                let left_out = held.skips(request, &self.access, &inputs);
                if left_out == Ok(true) {
                    each(skipped(*row, *index));
                    previous = None;
                    continue;
                }
                let ready = left_out
                    .and_then(|_| step::mapped_input(request, data))
                    .and_then(|mapped| {
                        let mapped = mapped.into_iter().chain(previous.take()).collect();
                        held.send(request, &self.access, inputs.clone(), mapped)
                    });
                held.renew(request);
                let mut next_step = Ok(None);
                let (response, origin) = match ready {
                    Ok((mut input, origin)) => {
                        if request.settings.cookies {
                            input.connection.kept = cookies.clone();
                        }
                        // As the checks do, a rule reads what the server really sent.
                        let received =
                            step::send(&input, &|| stop_reason().is_some(), &mut |response| {
                                if routed {
                                    next_step = step::jump(request, response);
                                }
                            });
                        if let Ok((response, _)) = &received {
                            jar::gather(&mut cookies, response);
                        }
                        (received, origin)
                    }
                    Err(reason) => (Err(reason.into()), String::new()),
                };
                let stopped = stop_reason();
                let capture = self.captures.get(&request.id).map(String::as_str);
                let (mut result, next, taken) = step::report(request, response, stopped, capture);
                previous = next;
                held.store(taken, &origin);
                result["row"] = json!(row);
                result["requestIndex"] = json!(index);
                if let Err(error) = next_step
                    && stopped.is_none()
                {
                    result["passed"] = json!(false);
                    result["error"] = json!(error);
                }
                let passed = result["passed"] == true;
                each(result);
                if !passed {
                    if let Some(reason) = stopped {
                        return reason;
                    }
                    if self.bail {
                        return "bailed";
                    }
                    state = "failed";
                }
                match next_step {
                    Ok(Some(Some(to))) => at = self.place(to).unwrap_or(self.steps.len()),
                    Ok(Some(None)) => at = self.steps.len(),
                    _ => {}
                }
            }
            // A request the rules passed over is listed, so a shorter run never looks complete.
            if routed {
                for (index, _) in self.steps.iter().filter(|(i, _)| !met.contains(i)) {
                    each(skipped(*row, *index));
                }
            }
        }
        state
    }
}
