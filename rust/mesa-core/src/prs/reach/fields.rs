//! The fields of twg's JSON, checked as core's zod schemas check them.

use serde_json::{Map, Value};

/// `z.number().int()`: a safe integer.
pub(crate) fn int(v: &Value) -> Option<f64> {
    let n = v.as_f64()?;
    (n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0).then_some(n)
}

pub(crate) fn obj<'a>(o: &'a Map<String, Value>, k: &str) -> Option<&'a Map<String, Value>> {
    o.get(k)?.as_object()
}

pub(crate) fn text<'a>(o: &'a Map<String, Value>, k: &str) -> Option<&'a str> {
    o.get(k)?.as_str()
}

/// An optional field: absent, or what `check` accepts (`Some(None)` for absent).
pub(crate) fn optional<'a, T>(
    o: &'a Map<String, Value>,
    k: &str,
    check: impl Fn(&'a Value) -> Option<T>,
) -> Option<Option<T>> {
    o.get(k).map_or(Some(None), |v| check(v).map(Some))
}

/// A nullish field: absent, null, or what `check` accepts.
pub(crate) fn nullish<'a, T>(
    o: &'a Map<String, Value>,
    k: &str,
    check: impl Fn(&'a Value) -> Option<T>,
) -> Option<Option<T>> {
    match o.get(k) {
        None | Some(Value::Null) => Some(None),
        Some(v) => check(v).map(Some),
    }
}

/// User: the account id, else (a former user) the uuid.
pub fn user(v: &Value) -> Option<String> {
    let o = v.as_object()?;
    let id = optional(o, "account_id", Value::as_str)?;
    let uuid = text(o, "uuid")?;
    Some(id.unwrap_or(uuid).to_owned())
}

/// Person: User and the display name.
pub(crate) fn person(v: &Value) -> Option<(String, String)> {
    let name = text(v.as_object()?, "display_name")?;
    Some((user(v)?, name.to_owned()))
}
