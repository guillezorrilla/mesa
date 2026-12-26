//! A Cloud Logging entry as Mesa shows it (logs/gcp.ts `cloudEntry`), with the reads of a raw one.

use serde_json::{Map, Value, json};

use crate::logs::cloud::query::{field_key, service_paths};

/// gcp.ts `NOT_FIELDS`: payload keys that are the entry itself, not context.
const NOT_FIELDS: [&str; 9] = [
    "message",
    "msg",
    "stack_trace",
    "stackTrace",
    "exception",
    "severity",
    "level",
    "time",
    "timestamp",
];

/// JS `String(value)`: a list's items joined by commas (null as empty), an object as
/// `[object Object]`.
pub fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => cli_help::js::number_to_string(n.as_f64().unwrap_or(f64::NAN)),
        Value::Array(items) => items
            .iter()
            .map(|v| {
                if v.is_null() {
                    String::new()
                } else {
                    js_string(v)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// `text.slice(0, max)` in UTF-16 units; a cut through a surrogate pair leaves U+FFFD.
pub fn slice16(text: &str, max: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() <= max {
        return text.to_owned();
    }
    String::from_utf16_lossy(&units[..max])
}

/// yaml-file.ts `valueAt`: the value at a dotted path, `None` for undefined; a string's
/// own properties (a code unit, its length) are read as JS reads them.
pub fn value_at(data: &Value, dotted: &str) -> Option<Value> {
    let index =
        |k: &str| -> Option<usize> { k.parse().ok().filter(|_| k == "0" || !k.starts_with('0')) };
    let mut node = data.clone();
    for k in dotted.split('.') {
        node = match node {
            Value::Object(mut map) => map.remove(k)?,
            Value::Array(mut items) => {
                let i = index(k).filter(|i| *i < items.len())?;
                items.swap_remove(i)
            }
            Value::String(s) => {
                let units: Vec<u16> = s.encode_utf16().collect();
                if k == "length" {
                    json!(units.len())
                } else {
                    json!(String::from_utf16(&[*units.get(index(k)?)?]).ok()?)
                }
            }
            _ => return None,
        };
    }
    Some(node)
}

/// A non-empty string's text, as `typeof v === 'string' && v` keeps it.
pub fn text_of(value: Option<Value>) -> Option<String> {
    value?.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

/// `value` with each object's keys in a JS object's order, as `JSON.stringify` writes them.
pub fn js_ordered(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(js_ordered).collect()),
        Value::Object(map) => Value::Object(crate::logs::cloud::config::js_object(
            map.iter()
                .map(|(k, v)| (k.clone(), js_ordered(v)))
                .collect(),
        )),
        other => other.clone(),
    }
}

/// gcp.ts `cloudEntry`: one entry as gcloud prints it, read.
pub fn cloud_entry(raw: &Value, gcp: &Value, project: &str) -> Value {
    let json = raw.get("jsonPayload").filter(|v| !v.is_null());
    let service = service_paths(gcp)
        .iter()
        .find_map(|path| text_of(value_at(raw, path)));
    let scalar = |k: &str, or: &str| match raw.get(k).filter(|v| !v.is_null()) {
        None => or.to_owned(),
        Some(v) => js_string(v),
    };
    let message = match (
        json.and_then(|j| j.get("message")).and_then(Value::as_str),
        raw.get("textPayload").and_then(Value::as_str),
    ) {
        (Some(m), _) if json.is_some_and(Value::is_object) => m.to_owned(),
        (_, Some(t)) => t.to_owned(),
        _ => {
            let payload = json
                .or(raw.get("protoPayload").filter(|v| !v.is_null()))
                .cloned()
                .unwrap_or(json!({}));
            crate::shared::formats::js_json::compact(&js_ordered(&payload))
        }
    };
    let mut fields = Map::new();
    if let Some(Value::Object(payload)) = json {
        for (key, value) in payload {
            if fields.len() >= 20 {
                break;
            }
            if NOT_FIELDS.contains(&key.as_str()) || !field_key(key) {
                continue;
            }
            if matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_)) {
                fields.insert(key.clone(), json!(slice16(&js_string(value), 200)));
            }
        }
    }
    let labels = raw.get("labels");
    let revision = text_of(value_at(raw, "resource.labels.revision_name"))
        .or_else(|| text_of(value_at(raw, "resource.labels.version_id")))
        .or_else(|| {
            labels
                .and_then(|l| l.get("k8s-pod/pod-template-hash"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        });
    if let Some(revision) = revision {
        fields.insert("revision".into(), json!(slice16(&revision, 200)));
    }
    json!({
        "project": project,
        "id": scalar("insertId", ""),
        "time": scalar("timestamp", ""),
        "severity": scalar("severity", "DEFAULT"),
        "service": service,
        "message": message,
        "trace": raw.get("trace").and_then(Value::as_str),
        "fields": fields,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_read_as_js_reads_them() {
        assert_eq!(slice16("ab", 1), "a");
        assert_eq!(slice16("a\u{1F600}", 2), "a\u{FFFD}");
        assert_eq!(js_string(&json!([1, null, "a"])), "1,,a");
        assert_eq!(js_string(&json!({"a": 1})), "[object Object]");
        let raw = json!({"s": "abc"});
        assert_eq!(value_at(&raw, "s.length").unwrap(), json!(3));
        assert_eq!(value_at(&raw, "s.1").unwrap(), json!("b"));
    }
}
