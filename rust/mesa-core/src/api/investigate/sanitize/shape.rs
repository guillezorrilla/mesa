//! Bound the JSON evidence included in an investigation.
use super::{fault, identifier, json_type};
use crate::api::store::sensitive;
use serde_json::{Map, Value, json};

/// Fields of an error that name the input at fault or the rule it broke.
const FAULT: [&str; 15] = [
    "loc",
    "field",
    "param",
    "parameter",
    "path",
    "pointer",
    "property",
    "instancepath",
    "type",
    "code",
    "rule",
    "keyword",
    "expected",
    "received",
    "constraint",
];

fn diagnostic_group(name: &str) -> bool {
    matches!(
        name,
        "error" | "errors" | "detail" | "details" | "violations" | "issues"
    )
}

/// Only prioritize existing names. No diagnostic values become request text.
pub(super) fn rejected_fields<'a>(value: &'a Value, fields: &mut Vec<&'a str>) {
    let Some(object) = value.as_object() else {
        return;
    };
    let issues = object
        .iter()
        .filter(|(key, _)| diagnostic_group(key))
        .flat_map(|(_, group)| {
            group
                .as_array()
                .map_or(std::slice::from_ref(group), Vec::as_slice)
        });
    for issue in std::iter::once(value).chain(issues).take(9) {
        if let Some(name) = issue["field"].as_str() {
            fields.push(name);
        }
        if let Some(path) = issue["loc"].as_array() {
            fields.extend(path.iter().take(12).filter_map(Value::as_str));
        }
    }
}

// Only descend through known validation envelopes. A customer object might also have a
// "code" or "type", even when the response is an HTTP error.
#[derive(Clone, Copy)]
enum Context {
    Shape,
    Diagnostic,
    Identifier,
    Location,
}

struct Shape<'a> {
    /// Values still described, so a large body stays a short message.
    left: usize,
    refused: bool,
    failed_fields: &'a [&'a str],
    partial: bool,
}

impl Shape<'_> {
    fn relevant(&self, name: &str) -> bool {
        self.failed_fields.contains(&name)
            || (self.refused && (FAULT.contains(&name) || diagnostic_group(name)))
    }

    fn of(&mut self, value: &Value, depth: usize, context: Context) -> Value {
        if self.left == 0 || depth > 8 {
            self.partial = true;
            return json!("...");
        }
        self.left -= 1;
        match value {
            Value::Null => Value::Null,
            Value::Bool(_) => json!("<boolean>"),
            Value::Number(n) if n.is_f64() => json!("<number>"),
            Value::Number(_) => json!("<integer>"),
            Value::String(text) if text == crate::api::MASK => json!(crate::api::MASK),
            Value::String(text) if text.is_empty() => json!("<empty string>"),
            Value::String(text)
                if matches!(context, Context::Identifier | Context::Location) && fault(text) =>
            {
                json!(text)
            }
            Value::String(_) => json!("<string>"),
            Value::Array(items) if matches!(context, Context::Location) => {
                self.partial |= items.len() > 12;
                items
                    .iter()
                    .take(12)
                    .map(|item| match item {
                        Value::String(text) if fault(text) => json!(text),
                        Value::Number(n) if n.as_u64().is_some_and(|n| n < 1000) => item.clone(),
                        _ => self.of(item, depth + 1, Context::Shape),
                    })
                    .collect()
            }
            Value::Array(items) => {
                let mut kinds: Vec<Value> = Vec::new();
                self.partial |= items.len() > 1;
                for item in items.iter().take(8) {
                    if self.left == 0 || kinds.len() == 3 {
                        self.partial = true;
                        break;
                    }
                    let child = match context {
                        Context::Diagnostic => Context::Diagnostic,
                        _ => Context::Shape,
                    };
                    let kind = self.of(item, depth + 1, child);
                    if self.left == 0 && !kinds.is_empty() {
                        break;
                    }
                    if !kinds.contains(&kind) {
                        kinds.push(kind);
                    }
                }
                Value::Array(kinds)
            }
            Value::Object(fields) => {
                let mut shape = Map::new();
                let diagnostic = matches!(context, Context::Diagnostic);
                let metadata = diagnostic
                    && (depth > 0
                        || fields.keys().any(|name| {
                            matches!(
                                name.as_str(),
                                "message" | "title" | "status" | "loc" | "instancePath"
                            )
                        })
                        || (fields.contains_key("field") && fields.contains_key("code")));
                // A large data field must not crowd out an error or a failed check.
                let omit_data = diagnostic
                    && fields.keys().any(|k| diagnostic_group(k))
                    && !self.failed_fields.contains(&"data");
                let mut ordered = Vec::new();
                for priority in [true, false] {
                    ordered.extend(
                        fields
                            .iter()
                            .filter(|(name, _)| {
                                !(omit_data && *name == "data") && self.relevant(name) == priority
                            })
                            .take(24 - ordered.len()),
                    );
                }
                self.partial |= ordered.len() < fields.len();
                for (name, value) in ordered {
                    if self.left == 0 {
                        self.partial = true;
                        break;
                    }
                    let key = name.to_ascii_lowercase();
                    let kind = if metadata
                        && matches!(key.as_str(), "expected" | "received")
                        && value
                            .as_str()
                            .is_some_and(|s| s == "integer" || json_type(s))
                    {
                        self.left -= 1;
                        value.clone()
                    } else if sensitive(name)
                        || self.refused
                            && matches!(
                                key.as_str(),
                                "input"
                                    | "value"
                                    | "received"
                                    | "rejectedvalue"
                                    | "payload"
                                    | "request"
                            )
                    {
                        self.left -= 1;
                        json!("[redacted]")
                    } else {
                        let child = match key.as_str() {
                            group if diagnostic && diagnostic_group(group) => Context::Diagnostic,
                            "loc" if metadata => Context::Location,
                            "expected" => Context::Shape,
                            // A plain path can be the request's own, including record values.
                            field if metadata && field != "path" && FAULT.contains(&field) => {
                                Context::Identifier
                            }
                            _ => Context::Shape,
                        };
                        self.of(value, depth + 1, child)
                    };
                    let name = if identifier(name) { name } else { "[name]" };
                    shape.insert(name.to_owned(), kind);
                }
                Value::Object(shape)
            }
        }
    }
}

pub(super) fn body(text: &str, refused: bool, failed_fields: &[&str]) -> String {
    if text.is_empty() {
        return "Body: empty".into();
    }
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return format!("Body: not JSON, {} bytes", text.len());
    };
    let mut shape = Shape {
        left: 96,
        refused,
        failed_fields,
        partial: false,
    };
    let context = if refused && value.is_object() {
        Context::Diagnostic
    } else {
        Context::Shape
    };
    let shown = shape.of(&value, 0, context);
    let sample = if shape.partial { " (sample)" } else { "" };
    format!("Body shape{sample}: {shown}")
}
