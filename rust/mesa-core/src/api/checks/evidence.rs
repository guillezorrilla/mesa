//! A masked value still proves that its field exists. Its type, value and children are unknown.
use super::{Check, MASK, Outcome, Response, Value};

#[derive(Clone, Copy)]
pub(in crate::api) enum Source {
    Live,
    Capture,
}

pub(super) const UNAVAILABLE: &str = "Unavailable (redacted in the captured response)";

impl Source {
    pub(super) fn protect(
        self,
        check: &Check,
        response: &Response,
        json: Option<&Value>,
        result: &mut Outcome,
    ) {
        if let Check::Not(inner) = check {
            return self.protect(inner, response, json, result);
        }
        let unavailable = match check {
            Check::Not(_) => return,
            Check::Status(_) | Check::StatusIn(_) | Check::WithinMs(_) => return,
            Check::Header { name, .. }
            | Check::HeaderContains { name, .. }
            | Check::HeaderMatches { name, .. } => {
                let mut present = false;
                let mut hidden = false;
                for header in &response.headers {
                    if header.key.eq_ignore_ascii_case(name) {
                        present = true;
                        hidden |= header.value.contains(MASK);
                    }
                    hidden |= header.key == MASK;
                }
                if !hidden {
                    return;
                }
                !present || !matches!(check, Check::Header { equals, .. } if equals.is_empty())
            }
            _ if response.body == MASK => true,
            // What a mask replaced may have held the text, and a live verdict already counted it.
            Check::BodyContains(text) => {
                if !response.body.contains(MASK)
                    || response.body.contains(text.as_str()) && !MASK.contains(text.as_str())
                {
                    return;
                }
                true
            }
            Check::JsonPointer(p)
            | Check::JsonType { pointer: p, .. }
            | Check::JsonEquals { pointer: p, .. }
            | Check::JsonContains { pointer: p, .. }
            | Check::JsonMatches { pointer: p, .. }
            | Check::JsonSchema { pointer: p, .. }
            | Check::JsonCompare { pointer: p, .. } => {
                let Some(body) = json else { return };
                match body.pointer(p) {
                    Some(v) if v == MASK => !matches!(check, Check::JsonPointer(_)),
                    Some(_) if matches!(check, Check::JsonType { .. }) => return,
                    // A mask may stand for what the pattern looks for.
                    Some(Value::String(s))
                        if matches!(check, Check::JsonMatches { .. }) && s.contains(MASK) =>
                    {
                        true
                    }
                    Some(v) if contains_mask(v) => matches!(
                        check,
                        Check::JsonEquals { .. }
                            | Check::JsonContains { .. }
                            | Check::JsonSchema { .. }
                    ),
                    None if hidden_parent(body, p) => true,
                    _ => return,
                }
            }
        };
        if unavailable && matches!(self, Self::Capture) {
            result.passed = false;
            result.actual = UNAVAILABLE.into();
        } else if result.actual != UNAVAILABLE {
            result.actual = match check {
                Check::Header { name, .. }
                | Check::HeaderContains { name, .. }
                | Check::HeaderMatches { name, .. }
                    if !super::sensitive(name) =>
                {
                    MASK
                }
                _ => "Hidden",
            }
            .into();
        }
    }
}

fn hidden_parent(body: &Value, mut pointer: &str) -> bool {
    while let Some((parent, _)) = pointer.rsplit_once('/') {
        if let Some(value) = body.pointer(parent) {
            return value == MASK;
        }
        pointer = parent;
    }
    false
}

fn contains_mask(value: &Value) -> bool {
    match value {
        Value::String(s) => s == MASK,
        Value::Object(fields) => fields.values().any(contains_mask),
        Value::Array(items) => items.iter().any(contains_mask),
        _ => false,
    }
}

// Check the full values before returning any clipped display text. Keep the live verdict.
pub(in crate::api) fn protect_display(
    tests: &[Check],
    response: &Response,
    outcomes: &mut [Outcome],
) {
    let json = super::response_json(tests, response);
    for (check, result) in tests.iter().zip(outcomes) {
        Source::Live.protect(check, response, json.as_ref(), result);
    }
}
