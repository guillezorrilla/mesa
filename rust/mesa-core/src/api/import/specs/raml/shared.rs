//! Traits and resource types: what they add, and the parameters written into them.
use super::super::{Object, Value};

/// Add what `more` has and `own` does not. A name that ends in `?` only adds to one that is there.
pub(super) fn merge(own: &mut Value, more: &Value) {
    let (Some(fields), Some(more)) = (own.as_object_mut(), more.as_object()) else {
        if own.is_null() {
            *own = more.clone();
        }
        return;
    };
    for (key, value) in more {
        let optional = key.strip_suffix('?');
        match fields.get_mut(optional.unwrap_or(key)) {
            Some(mine) => merge(mine, value),
            None if optional.is_some() => {}
            None => {
                fields.insert(key.clone(), value.clone());
            }
        }
    }
}

/// The value of `name` or `name | !function`.
fn parameter(inside: &str, given: &Object) -> Option<Value> {
    let mut parts = inside.split('|').map(str::trim);
    let mut value = given.get(parts.next()?)?.clone();
    for function in parts {
        let text = value.as_str()?;
        value = match function {
            "!uppercase" => text.to_uppercase(),
            "!lowercase" => text.to_lowercase(),
            "!singularize" => match text.strip_suffix("ies") {
                Some(stem) => format!("{stem}y"),
                None => text.strip_suffix('s').unwrap_or(text).into(),
            },
            "!pluralize" => match text.strip_suffix('y') {
                Some(stem) => format!("{stem}ies"),
                None => format!("{}s", text.trim_end_matches('s')),
            },
            _ => return None,
        }
        .into();
    }
    Some(value)
}

fn text(written: &str, given: &Object) -> Value {
    let whole = written
        .strip_prefix("<<")
        .and_then(|t| t.strip_suffix(">>"));
    if let Some(value) = whole.and_then(|inside| parameter(inside, given)) {
        return value;
    }
    let mut out = String::new();
    let mut rest = written;
    while let Some((before, after)) = rest.split_once("<<") {
        let Some((inside, after)) = after.split_once(">>") else {
            break;
        };
        out.push_str(before);
        match parameter(inside, given) {
            Some(Value::String(value)) => out.push_str(&value),
            Some(value) => out.push_str(&value.to_string()),
            None => out.push_str(&format!("<<{inside}>>")),
        }
        rest = after;
    }
    Value::String(out + rest)
}

pub(super) fn filled(node: &Value, given: &Object) -> Value {
    match node {
        Value::String(written) => text(written, given),
        Value::Array(items) => items.iter().map(|item| filled(item, given)).collect(),
        Value::Object(fields) => {
            let fields = fields.iter().map(|(key, value)| {
                let key = match text(key, given) {
                    Value::String(key) => key,
                    other => other.to_string(),
                };
                (key, filled(value, given))
            });
            Value::Object(fields.collect())
        }
        other => other.clone(),
    }
}

/// Whether a parameter is left that nobody gave.
pub(super) fn unfilled(node: &Value) -> bool {
    match node {
        Value::String(text) => text.contains("<<"),
        Value::Array(items) => items.iter().any(unfilled),
        Value::Object(fields) => fields
            .iter()
            .any(|(key, value)| key.contains("<<") || unfilled(value)),
        _ => false,
    }
}
