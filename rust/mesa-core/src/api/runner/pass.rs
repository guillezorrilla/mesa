//! One ordered replay of the chosen steps over the chosen rows, with its own captures.
use super::{
    access::{Access, Captures},
    dataset::{self, Dataset},
    step,
};
use crate::api::{Pair, Request};
use crate::cli::output::Failure;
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
}

/// Only the asked rows, which keep their number so a rerun can be compared with the first run.
pub(super) fn rows(data: Option<Dataset>, only: Option<Vec<usize>>) -> Result<Vec<Row>, Failure> {
    let all = dataset::rows(data).map_err(Failure::usage)?;
    let count = all.len();
    let numbered = (1..).zip(all);
    let Some(only) = only else {
        return Ok(numbered.collect());
    };
    let wanted: HashSet<usize> = only.iter().copied().collect();
    if wanted.is_empty()
        || wanted.len() != only.len()
        || !wanted.iter().all(|n| (1..=count).contains(n))
    {
        return Err(Failure::usage(
            "Choose distinct row numbers of the dataset, from 1.",
        ));
    }
    Ok(numbered.filter(|(n, _)| wanted.contains(n)).collect())
}

impl Pass {
    /// Send every step once. `each` gets its outcome, and the result is the state of the run.
    pub fn run(
        &self,
        stop_reason: &dyn Fn() -> Option<&'static str>,
        each: &mut dyn FnMut(Value),
    ) -> &'static str {
        let mut held = Captures::default();
        let mut state = "passed";
        for (row, data) in &self.rows {
            let mut inputs = self.variables.clone();
            inputs.extend_from_slice(data);
            let mut previous = None;
            for (index, request) in &self.steps {
                if let Some(reason) = stop_reason() {
                    return reason;
                }
                let ready = step::mapped_input(request, data).and_then(|mapped| {
                    let mapped = mapped.into_iter().chain(previous.take()).collect();
                    held.send(request, &self.access, inputs.clone(), mapped)
                });
                held.renew(request);
                let (response, origin) = match ready {
                    Ok((input, origin)) => {
                        (step::send(&input, &|| stop_reason().is_some()), origin)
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
