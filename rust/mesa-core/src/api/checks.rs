//! Evaluate saved expectations against the final response. No scripts or shell commands.
mod evidence;
pub(super) mod pattern;
mod suggest;

use super::schema::Schema;
use super::{Check, JsonType, MASK, Outcome, Response, credential_text, sensitive};
use serde_json::Value;

pub(super) use evidence::{Source, protect_display};
pub(super) use suggest::suggest;

const SHOWN: usize = 200;
/// From here on a double no longer holds every whole number.
const EXACT: f64 = 9_007_199_254_740_992.0;

impl Check {
    /// The field this reads, when it reads one.
    fn pointer(&self) -> Option<&str> {
        match self {
            Self::JsonPointer(pointer)
            | Self::JsonType { pointer, .. }
            | Self::JsonEquals { pointer, .. }
            | Self::JsonContains { pointer, .. }
            | Self::JsonMatches { pointer, .. }
            | Self::JsonSchema { pointer, .. }
            | Self::JsonCompare { pointer, .. } => Some(pointer),
            Self::Not(inner) => inner.pointer(),
            _ => None,
        }
    }

    /// Whether a script could compare this at all. Reading through a missing value throws there, and
    /// text or a rounded number would compare by other rules.
    pub(super) fn comparable(&self, response: &Response) -> bool {
        let Some(p) = self.pointer() else {
            return true;
        };
        let Ok(body) = serde_json::from_str::<Value>(&response.body) else {
            return false;
        };
        let parent = p.rsplit_once('/').map_or(p, |(parent, _)| parent);
        let Some(value) = body.pointer(p) else {
            return !matches!(self, Self::JsonCompare { .. })
                && body
                    .pointer(parent)
                    .is_some_and(|v| v.is_object() || v.is_array());
        };
        !imprecise(value)
            && match self {
                Self::JsonCompare { length: true, .. } => value.is_array() || value.is_string(),
                Self::JsonCompare { .. } => value.is_number(),
                _ => true,
            }
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        match self {
            Self::Not(inner) => match **inner {
                Self::Not(_) | Self::WithinMs(_) | Self::JsonCompare { .. } => {
                    Err("Turn around the comparison itself instead.".into())
                }
                Self::JsonSchema { .. } => Err("A schema check cannot be turned around.".into()),
                _ => inner.validate(),
            },
            Self::JsonCompare {
                pointer: p, than, ..
            } => {
                pointer(p)?;
                if than.abs() >= EXACT || !than.is_finite() {
                    return Err("Compare with a number below 9007199254740992.".into());
                }
                Ok(())
            }
            Self::Status(n) if !(100..=599).contains(n) => {
                Err("Expected status must be 100 to 599.".into())
            }
            Self::StatusIn(codes)
                if !statuses(codes).any(|_| true) || !statuses(codes).all(|s| s.is_some()) =>
            {
                Err("List statuses such as 200, 201 or 2xx.".into())
            }
            Self::BodyContains(text) if text.is_empty() || text.len() > 512 => {
                Err("Enter up to 512 bytes of text to find in the body.".into())
            }
            Self::BodyContains(text) if credential_text(text) => {
                Err("Check for text that is not a credential.".into())
            }
            Self::WithinMs(0) => Err("Enter a positive response time.".into()),
            Self::Header { name, .. } if !super::model::token(name) => {
                Err("Enter a valid header name.".into())
            }
            Self::Header { name, equals }
                if !equals.is_empty() && (sensitive(name) || credential_text(equals)) =>
            {
                Err("Leave the value of a private header empty to check that it is present.".into())
            }
            Self::HeaderContains { name, contains } => {
                if !super::model::token(name) {
                    return Err("Enter a valid header name.".into());
                }
                if contains.is_empty() || contains.len() > 512 {
                    return Err("Enter up to 512 bytes of text to find in the header.".into());
                }
                if sensitive(name) || credential_text(contains) {
                    return Err("Check only that a private header is present.".into());
                }
                Ok(())
            }
            Self::HeaderMatches {
                name,
                pattern: text,
                ignore_case,
            } => {
                if !super::model::token(name) {
                    return Err("Enter a valid header name.".into());
                }
                if sensitive(name) || credential_text(text) {
                    return Err("Check only that a private header is present.".into());
                }
                pattern::compiled(text, *ignore_case).map(|_| ())
            }
            Self::JsonMatches {
                pointer: p,
                pattern: text,
                ignore_case,
            } => {
                pointer(p)?;
                if private(p, &Value::Null) || credential_text(text) {
                    return Err("Check the type of a private field instead of its value.".into());
                }
                pattern::compiled(text, *ignore_case).map(|_| ())
            }
            Self::JsonSchema { pointer: p, schema } => {
                pointer(p)?;
                if credential_text(schema) {
                    return Err("Leave credentials out of the schema.".into());
                }
                Schema::read(schema).map(|_| ())
            }
            Self::JsonPointer(p) if p.is_empty() => {
                Err("Enter a JSON pointer such as /data/0/id.".into())
            }
            Self::JsonPointer(p) | Self::JsonType { pointer: p, .. } => pointer(p),
            Self::JsonEquals { pointer: p, equals } => {
                pointer(p)?;
                let expected = serde_json::from_str(equals).map_err(
                    |_| r#"Enter the expected value as JSON, such as 42, true or "open"."#,
                )?;
                if private(p, &expected) {
                    return Err("Check the type of a private field instead of its value.".into());
                }
                if imprecise(&expected) {
                    return Err("This number exceeds the precision of an exact JSON check. Check its type instead.".into());
                }
                Ok(())
            }
            Self::JsonContains {
                pointer: p,
                contains,
            } => {
                pointer(p)?;
                let part = serde_json::from_str::<Value>(contains)
                    .ok()
                    .filter(|v| !v.is_object() && !v.is_array() && v != "")
                    .ok_or(r#"Enter the text or item to find as JSON, such as "open" or 42."#)?;
                if private(p, &part) {
                    return Err("Check the type of a private field instead of its value.".into());
                }
                if imprecise(&part) {
                    return Err("This number exceeds the precision of an exact JSON check. Check its type instead.".into());
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

fn headers<'a>(response: &'a Response, name: &str) -> impl Iterator<Item = &'a str> {
    let named = response
        .headers
        .iter()
        .filter(move |h| h.key.eq_ignore_ascii_case(name));
    named.map(|h| h.value.as_str())
}

/// As Postman's `include`: part of a string, or an equal item of an array.
fn includes(value: &Value, part: &Value) -> bool {
    match (value, part) {
        (Value::String(text), Value::String(part)) => text.contains(part.as_str()),
        (Value::Array(items), part) => items.iter().any(|v| !imprecise(v) && v == part),
        _ => false,
    }
}

/// The first and last status of each listed code or class, or none for one that is neither.
fn statuses(codes: &str) -> impl Iterator<Item = Option<(u16, u16)>> + '_ {
    codes.split(',').map(|code| {
        let code = code.trim();
        let (first, last) = match code.strip_suffix("xx") {
            Some(class) if class.len() == 1 => (format!("{class}00"), format!("{class}99")),
            _ => (code.into(), code.into()),
        };
        let range = (first.parse().ok()?, last.parse().ok()?);
        (first.len() == 3 && (100..=599).contains(&range.0)).then_some(range)
    })
}

// An empty pointer is the whole body.
fn pointer(p: &str) -> Result<(), String> {
    if (!p.is_empty() && !p.starts_with('/'))
        || p.len() > 512
        || p.split('~')
            .skip(1)
            .any(|part| !part.starts_with(['0', '1']))
    {
        return Err("Enter a JSON pointer such as /data/0/id.".into());
    }
    Ok(())
}

fn response_json(checks: &[Check], response: &Response) -> Option<Value> {
    checks
        .iter()
        .any(|check| check.pointer().is_some())
        .then(|| serde_json::from_str::<Value>(&response.body).ok())
        .flatten()
}

pub(super) fn evaluate(checks: &[Check], response: &Response, source: Source) -> Vec<Outcome> {
    let json = response_json(checks, response);
    checks
        .iter()
        .map(|check| {
            let mut result = outcome(check, response, json.as_ref());
            if matches!(source, Source::Capture) {
                source.protect(check, response, json.as_ref(), &mut result);
            }
            result
        })
        .collect()
}

fn outcome(check: &Check, response: &Response, json: Option<&Value>) -> Outcome {
    let field = |p: &str| json.and_then(|body| body.pointer(p));
    let absent = |p: &str| json.map_or("The body is not JSON".into(), |body| missing(body, p));
    let (label, expected, actual, passed) = match check {
        Check::Not(inner) => {
            let found = outcome(inner, response, json);
            // `include` throws on a header that is not there, so its opposite fails as well.
            let named = match &**inner {
                Check::HeaderContains { name, .. } | Check::HeaderMatches { name, .. } => {
                    headers(response, name).next().is_some()
                }
                _ => true,
            };
            let known = named
                && inner.pointer().is_none_or(|p| {
                    let within = p.rsplit_once('/').map_or(p, |(parent, _)| parent);
                    let value = field(p);
                    // Reading through a missing value fails, and only text and lists hold other values.
                    field(within).is_some_and(|v| p.is_empty() || v.is_object() || v.is_array())
                        && !value.is_some_and(imprecise)
                        && (!matches!(**inner, Check::JsonContains { .. })
                            || value.is_some_and(|v| v.is_string() || v.is_array()))
                        && (!matches!(**inner, Check::JsonMatches { .. })
                            || value.is_some_and(Value::is_string))
                });
            (
                format!("Not: {}", found.label),
                format!("Not {}", found.expected),
                if known {
                    found.actual
                } else {
                    "Nothing to compare".into()
                },
                known && !found.passed,
            )
        }
        Check::JsonCompare {
            pointer: p,
            length,
            relation,
            than,
        } => {
            let size = |value: &Value| match value {
                Value::Array(items) if *length => Some(items.len() as f64),
                Value::Object(fields) if *length => fields.get("length")?.as_f64(),
                // As JavaScript counts it.
                Value::String(text) if *length => Some(text.encode_utf16().count() as f64),
                Value::Number(n) if !length => n.as_f64().filter(|n| n.abs() < EXACT),
                _ => None,
            };
            let what = if *length { " length" } else { "" };
            (
                format!("{}{what} is {} {than}", place(p), relation.name()),
                format!("{} {than}", relation.name()),
                match field(p) {
                    None => absent(p),
                    Some(v) if *length => size(v).map_or_else(
                        || format!("{} has no length", JsonType::of(v).name()),
                        |size| size.to_string(),
                    ),
                    Some(v) => shown(p, v),
                },
                field(p)
                    .and_then(size)
                    .is_some_and(|value| relation.holds(value, *than)),
            )
        }
        Check::Status(code) => (
            format!("Status equals {code}"),
            code.to_string(),
            response.status.to_string(),
            response.status == *code,
        ),
        Check::StatusIn(codes) => (
            format!("Status is one of {}", clip(codes)),
            clip(codes),
            response.status.to_string(),
            statuses(codes)
                .flatten()
                .any(|(first, last)| (first..=last).contains(&response.status)),
        ),
        Check::BodyContains(text) => {
            let found = response.body.contains(text.as_str());
            (
                format!("Body contains {}", clip(text)),
                clip(text),
                if found { "Found" } else { "Not found" }.into(),
                found,
            )
        }
        Check::WithinMs(ms) => (
            format!("Response within {ms} ms"),
            format!("{ms} ms or less"),
            format!("{} ms", response.elapsed_ms),
            response.elapsed_ms <= u64::from(*ms),
        ),
        Check::Header { name, equals } => {
            let values: Vec<&str> = headers(response, name).collect();
            let any = equals.is_empty();
            (
                if any {
                    format!("Header {name} is present")
                } else {
                    format!("Header {name} equals {equals}")
                },
                if any {
                    "Any value".into()
                } else {
                    clip(equals)
                },
                if values.is_empty() {
                    "Missing".into()
                } else if sensitive(name) {
                    "Hidden".into()
                } else {
                    clip(&values.join(", "))
                },
                if any {
                    !values.is_empty()
                } else {
                    values.contains(&equals.trim())
                },
            )
        }
        Check::HeaderContains { name, contains } => {
            let values: Vec<&str> = headers(response, name).collect();
            (
                format!("Header {name} contains {contains}"),
                clip(contains),
                if values.is_empty() {
                    "Missing".into()
                } else {
                    clip(&values.join(", "))
                },
                values.iter().any(|value| value.contains(contains)),
            )
        }
        Check::HeaderMatches {
            name,
            pattern: text,
            ignore_case,
        } => {
            let values: Vec<&str> = headers(response, name).collect();
            let written = written(text, *ignore_case);
            (
                format!("Header {name} matches {}", clip(&written)),
                clip(&written),
                if values.is_empty() {
                    "Missing".into()
                } else {
                    clip(&values.join(", "))
                },
                pattern::compiled(text, *ignore_case)
                    .is_ok_and(|pattern| values.iter().any(|v| pattern::finds(&pattern, v))),
            )
        }
        Check::JsonMatches {
            pointer: p,
            pattern: text,
            ignore_case,
        } => {
            let written = written(text, *ignore_case);
            (
                format!("{} matches {}", place(p), clip(&written)),
                clip(&written),
                field(p).map_or_else(|| absent(p), |v| shown(p, v)),
                field(p).and_then(Value::as_str).is_some_and(|value| {
                    pattern::compiled(text, *ignore_case)
                        .is_ok_and(|pattern| pattern::finds(&pattern, value))
                }),
            )
        }
        Check::JsonSchema { pointer: p, schema } => {
            let fault = match (field(p), Schema::read(schema)) {
                (None, _) => Some(absent(p)),
                (_, Err(reason)) => Some(reason),
                (Some(value), Ok(schema)) => schema.fault(value, ""),
            };
            (
                format!("{} matches the schema", place(p)),
                "The schema".into(),
                clip(fault.as_deref().unwrap_or("Matches")),
                fault.is_none(),
            )
        }
        Check::JsonPointer(p) => (
            format!("JSON contains {p}"),
            "Any value".into(),
            field(p).map_or_else(|| absent(p), |v| shown(p, v)),
            field(p).is_some(),
        ),
        Check::JsonType { pointer: p, r#type } => (
            format!("{} is {}", place(p), r#type.name()),
            r#type.name().into(),
            field(p).map_or_else(
                || absent(p),
                |v| match v {
                    Value::Object(_) | Value::Array(_) | Value::Null => {
                        JsonType::of(v).name().into()
                    }
                    _ => format!("{}: {}", JsonType::of(v).name(), shown(p, v)),
                },
            ),
            field(p).is_some_and(|v| JsonType::of(v) == *r#type),
        ),
        Check::JsonContains {
            pointer: p,
            contains,
        } => (
            format!("{} contains {}", place(p), clip(contains)),
            clip(contains),
            field(p).map_or_else(|| absent(p), |v| shown(p, v)),
            field(p).is_some_and(|v| {
                serde_json::from_str(contains).is_ok_and(|part| includes(v, &part))
            }),
        ),
        Check::JsonEquals { pointer: p, equals } => (
            format!("{} equals {}", place(p), clip(equals)),
            clip(equals),
            field(p).map_or_else(|| absent(p), |v| shown(p, v)),
            field(p).is_some_and(|v| {
                !imprecise(v) && serde_json::from_str::<Value>(equals).is_ok_and(|e| e == *v)
            }),
        ),
    };
    Outcome {
        label,
        passed,
        expected,
        actual,
    }
}

/// A pattern as JavaScript writes it.
fn written(pattern: &str, ignore_case: bool) -> String {
    format!("/{pattern}/{}", if ignore_case { "i" } else { "" })
}

fn place(pointer: &str) -> &str {
    if pointer.is_empty() { "Body" } else { pointer }
}

fn clip(text: &str) -> String {
    match text.char_indices().nth(SHOWN) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.into(),
    }
}

fn shown(pointer: &str, value: &Value) -> String {
    if private(pointer, value) {
        "Hidden".into()
    } else if imprecise(value) {
        "Number exceeds exact precision".into()
    } else {
        clip(&value.to_string())
    }
}

// serde_json keeps i64 and u64 intact, but silently falls back to f64 outside that range.
pub(super) fn imprecise(value: &Value) -> bool {
    match value {
        Value::Number(n) if n.is_f64() => n.as_f64().is_some_and(|n| n.abs() >= EXACT),
        Value::Object(fields) => fields.values().any(imprecise),
        Value::Array(items) => items.iter().any(imprecise),
        _ => false,
    }
}

pub(super) fn private(pointer: &str, value: &Value) -> bool {
    fn holds(value: &Value) -> bool {
        match value {
            Value::Object(fields) => fields
                .iter()
                .any(|(key, v)| sensitive(key) || credential_text(key) || holds(v)),
            Value::Array(items) => items.iter().any(holds),
            Value::String(text) => text == MASK || credential_text(text),
            _ => false,
        }
    }
    pointer
        .split('/')
        .any(|part| sensitive(&part.replace("~1", "/").replace("~0", "~")))
        || holds(value)
}

// Name the nearest parent that exists, so a typo and an empty list read differently.
fn missing(body: &Value, pointer: &str) -> String {
    let mut at = pointer;
    while let Some((parent, _)) = at.rsplit_once('/') {
        if let Some(value) = body.pointer(parent) {
            let found = match value {
                Value::Object(fields) if !fields.is_empty() => {
                    let names: Vec<&str> = fields.keys().map(String::as_str).collect();
                    format!("has {}", clip(&names.join(", ")))
                }
                Value::Array(items) => format!("is an array of {}", items.len()),
                Value::Object(_) => "is an empty object".into(),
                other => format!("is {}", JsonType::of(other).name()),
            };
            return format!("Missing. {} {found}", place(parent));
        }
        at = parent;
    }
    "Missing".into()
}

#[cfg(test)]
mod regression;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Pair;

    #[test]
    fn api_test_coverage_shows_expected_and_actual_without_private_values() {
        let response = Response {
            status: 422,
            elapsed_ms: 25,
            headers: vec![Pair {
                key: "set-cookie".into(),
                value: "tide=invented".into(),
                enabled: true,
                description: String::new(),
            }],
            body: r#"{"items":[null],"count":"2","token":"invented"}"#.into(),
            bytes: 47,
            outcomes: vec![],
            exchange: None,
        };
        let checks: Vec<Check> = serde_json::from_value(serde_json::json!([
            {"kind":"status","value":200},
            {"kind":"withinMs","value":25},
            {"kind":"jsonPointer","value":"/items/0"},
            {"kind":"jsonPointer","value":"/items/1"},
            {"kind":"header","value":{"name":"Set-Cookie","equals":""}},
            {"kind":"jsonType","value":{"pointer":"/count","type":"number"}},
            {"kind":"jsonEquals","value":{"pointer":"/count","equals":"\"2\""}},
            {"kind":"jsonType","value":{"pointer":"/token","type":"string"}},
        ]))
        .unwrap();
        assert!(checks.iter().all(|c| c.validate().is_ok()));
        let results: Vec<(bool, String)> = evaluate(&checks, &response, Source::Live)
            .into_iter()
            .map(|r| (r.passed, r.actual))
            .collect();
        let expected = [
            (false, "422"),
            (true, "25 ms"),
            (true, "null"),
            (false, "Missing. /items is an array of 1"),
            (true, "Hidden"),
            (false, "string: \"2\""),
            (true, "\"2\""),
            (true, "string: Hidden"),
        ];
        assert_eq!(results, expected.map(|(ok, said)| (ok, said.to_owned())));
        for (pointer, equals) in [("/count", "open"), ("/token", "\"x\""), ("/items/~2", "1")] {
            let check = Check::JsonEquals {
                pointer: pointer.into(),
                equals: equals.into(),
            };
            assert!(check.validate().is_err(), "{pointer}");
        }
    }
}
