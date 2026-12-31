//! Sanitized mock examples and the ordered calls a flow makes to them after its first check.
use super::mock;
use crate::agents::ask::Named;
use crate::api::investigate::identifier;
use crate::api::{MASK, sensitive};
use crate::cli::output::Failure;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const VALUE: &str = "{value}";
/// Fields whose one-word text a flow can branch on. All other text is masked.
const WORDS: [&str; 6] = ["status", "state", "type", "kind", "result", "phase"];

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
enum Method {
    Get,
    Post,
}

impl Method {
    fn name(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reply {
    method: Method,
    path: String,
    pub(super) status: u16,
    pub(super) body: Value,
}

impl Reply {
    /// Exact on the method and the whole target, so a query or another case never matches.
    pub(super) fn serves(&self, line: &str) -> bool {
        line == format!("{} {} HTTP/1.1", self.method.name(), self.path)
    }

    pub(super) fn sanitize(&mut self) {
        clean(&mut self.body, false);
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum StepBranch {
    Next,
    /// Make this call again with the value it just mapped.
    Again,
    Pass,
    Fail,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Step {
    method: Method,
    path: String,
    /// The JSON pointer of the scalar to test and hand to the next call.
    map: String,
    /// Its text. Empty accepts any value.
    equals: String,
    on_true: StepBranch,
    on_false: StepBranch,
    /// How often `again` may repeat this call before the run fails.
    #[serde(default = "times", skip_serializing_if = "is_times")]
    repeat: u8,
}

fn times() -> u8 {
    10
}

fn is_times(repeat: &u8) -> bool {
    *repeat == times()
}

/// What one call sent and got back.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Taken {
    method: Method,
    path: String,
    input: String,
    pub(super) status: Option<u16>,
    pub(super) unmatched: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    can_add_example: Option<bool>,
    value: Option<String>,
    pub(super) branch: Option<StepBranch>,
}

impl Taken {
    pub(super) fn check_example_path(&mut self) {
        self.can_add_example = self.unmatched.then(|| path(&self.path, false));
    }

    /// A path that still has its placeholder was never sent.
    pub(super) fn sent(&self) -> bool {
        !self.path.contains(VALUE)
    }
}

fn clean(value: &mut Value, word: bool) {
    match value {
        Value::Object(fields) => {
            fields.retain(|key, _| identifier(key));
            for (key, field) in fields.iter_mut() {
                if sensitive(key) {
                    *field = json!(MASK);
                } else {
                    clean(field, WORDS.contains(&key.as_str()));
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                clean(item, word);
            }
        }
        Value::String(text) => {
            if !word || !identifier(text) {
                *text = MASK.into();
            }
        }
        // A longer number may be a phone, a card or an account.
        Value::Number(number) => {
            if number
                .as_i64()
                .is_none_or(|n| !(-999_999..=999_999).contains(&n))
            {
                *value = json!(0);
            }
        }
        Value::Null | Value::Bool(_) => {}
    }
}

fn segment(text: &str) -> bool {
    identifier(text) || ((1..=6).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()))
}

fn path(text: &str, mapped: bool) -> bool {
    text.len() <= 120
        && text.strip_prefix('/').is_some_and(|rest| {
            rest.split('/')
                .all(|s| segment(s) || (mapped && s == VALUE))
        })
}

pub(super) fn validate(examples: &[Reply], steps: &[Step]) -> Result<(), Failure> {
    let refuse = |reason: &str| Err(Failure::usage(reason));
    if examples.len() > 8 || steps.len() > 8 {
        return refuse("Use at most 8 mock examples and 8 flow calls.");
    }
    for (i, example) in examples.iter().enumerate() {
        if !path(&example.path, false)
            || !(200..=599).contains(&example.status)
            || matches!(example.status, 204 | 205 | 304)
            || example.body.to_string().len() > 4096
        {
            return refuse(
                "Give each mock example a plain path such as /orders/42, a status from 200 to 599 that allows a body, and at most 4 KiB of JSON.",
            );
        }
        if examples[..i]
            .iter()
            .any(|e| e.method == example.method && e.path == example.path)
        {
            return refuse("Use one mock example for each method and path.");
        }
    }
    for step in steps {
        if !(1..=20).contains(&step.repeat) {
            return refuse("Repeat a flow call from 1 to 20 times.");
        }
        if !path(&step.path, true) || !path(&step.map, false) || step.equals.len() > 64 {
            return refuse(
                "Give each flow call a path such as /orders/{value}, a JSON path such as /status and at most 64 characters to compare.",
            );
        }
    }
    if steps
        .last()
        .is_some_and(|s| s.on_true == StepBranch::Next || s.on_false == StepBranch::Next)
    {
        return refuse("End the last flow call with pass or fail.");
    }
    Ok(())
}

impl Step {
    fn take(&self, input: String, examples: &[Reply], running: Option<&Named>) -> Taken {
        let mut taken = Taken {
            method: self.method,
            path: self.path.clone(),
            input,
            status: None,
            unmatched: false,
            can_add_example: None,
            value: None,
            branch: None,
        };
        if !taken.sent() && segment(&taken.input) {
            taken.path = self.path.replace(VALUE, &taken.input);
        }
        if !taken.sent() {
            return taken;
        }
        let body = match self.method {
            Method::Get => String::new(),
            Method::Post => json!({"value": taken.input}).to_string(),
        };
        let Some((status, unmatched, body)) =
            mock::play(self.method.name(), &taken.path, body, examples, running)
        else {
            return taken;
        };
        taken.status = Some(status);
        taken.unmatched = unmatched;
        if unmatched {
            taken.check_example_path();
            return taken;
        }
        taken.value = serde_json::from_str::<Value>(&body).ok().and_then(|body| {
            match body.pointer(&self.map)? {
                Value::String(text) => Some(text.clone()),
                scalar @ (Value::Bool(_) | Value::Number(_)) => Some(scalar.to_string()),
                _ => None,
            }
        });
        let matched = status < 400
            && taken
                .value
                .as_ref()
                .is_some_and(|value| self.equals.is_empty() || *value == self.equals);
        taken.branch = Some(if matched { self.on_true } else { self.on_false });
        taken
    }
}

/// Each call gets the value the one before it mapped. No answer, no matching example or a loop
/// that reaches its limit fails.
pub(super) fn run(
    steps: &[Step],
    examples: &[Reply],
    first: String,
    running: Option<&Named>,
) -> (Vec<Taken>, bool) {
    let mut calls = Vec::new();
    let mut input = first;
    for step in steps {
        let mut repeats = 0;
        loop {
            if running.is_some_and(Named::cancelled) {
                return (calls, false);
            }
            let taken = step.take(input.clone(), examples, running);
            let branch = taken.branch;
            // A loop often ends on a missing value, such as the page after the last one.
            input = match &taken.value {
                Some(value) => value.clone(),
                None if repeats > 0 || branch == Some(StepBranch::Again) => input,
                None => String::new(),
            };
            calls.push(taken);
            match branch {
                Some(StepBranch::Next) => break,
                Some(StepBranch::Again) if repeats < step.repeat => repeats += 1,
                _ => return (calls, branch == Some(StepBranch::Pass)),
            }
        }
    }
    (calls, false)
}
