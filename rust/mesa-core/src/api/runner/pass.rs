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

impl Pass {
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
        for (row, data) in &self.rows {
            let mut inputs = self.variables.clone();
            inputs.extend_from_slice(data);
            let mut previous = None;
            for (index, request) in &self.steps {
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
                held.store(step::sets(request), "");
                let ready = step::mapped_input(request, data).and_then(|mapped| {
                    let mapped = mapped.into_iter().chain(previous.take()).collect();
                    held.send(request, &self.access, inputs.clone(), mapped)
                });
                held.renew(request);
                let (response, origin) = match ready {
                    Ok((mut input, origin)) => {
                        if request.settings.cookies {
                            input.connection.kept = cookies.clone();
                        }
                        let received = step::send(&input, &|| stop_reason().is_some());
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
            }
        }
        state
    }
}
