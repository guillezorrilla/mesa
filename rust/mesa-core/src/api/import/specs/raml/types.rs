//! The types of a RAML file as JSON schemas.
use super::super::{Object, Value, json};
use super::DEEPEST;

/// RAML's own spelling of an optional name, and whether it is required.
pub(super) fn named(key: &str, node: &Value, strict: bool) -> (String, bool) {
    match key.strip_suffix('?') {
        Some(name) if node["required"].is_null() => (name.into(), false),
        _ => (key.into(), node["required"].as_bool().unwrap_or(strict)),
    }
}

/// The maps of `node`, whether written as one map or as a list of small ones.
pub(super) fn entries(node: &Value) -> Vec<(&String, &Value)> {
    let maps = node
        .as_array()
        .map_or(std::slice::from_ref(node), Vec::as_slice);
    maps.iter().filter_map(Value::as_object).flatten().collect()
}

/// A JSON schema written as text.
fn json_schema(written: &str) -> Option<Value> {
    let text = written.trim_start();
    serde_json::from_str(text.strip_prefix('{').map(|_| text)?).ok()
}

pub(super) fn schema(node: &Value, depth: usize) -> Value {
    if depth > DEEPEST {
        return json!({});
    }
    match node {
        Value::String(name) => json_schema(name).unwrap_or_else(|| named_type(name)),
        Value::Array(parents) => {
            let parents: Vec<Value> = parents.iter().map(|p| schema(p, depth + 1)).collect();
            json!({"allOf":parents})
        }
        Value::Object(fields) => {
            // RAML 0.8 and a body can hold a JSON schema as text.
            if let Some(written) = fields.get("schema").or_else(|| fields.get("type"))
                && let Some(parsed) = written.as_str().and_then(json_schema)
            {
                return parsed;
            }
            let base = fields.get("type").or_else(|| fields.get("schema"));
            let mut out = match base {
                Some(base) => schema(base, depth + 1),
                None if fields.contains_key("properties") => json!({"type":"object"}),
                None if fields.contains_key("items") => json!({"type":"array"}),
                None => json!({"type":"string"}),
            };
            if let Some(items) = fields.get("items") {
                out = json!({"type":"array","items":schema(items, depth + 1)});
            }
            if fields.contains_key("properties") {
                let own: Object = entries(&fields["properties"])
                    .into_iter()
                    .filter(|(key, _)| !key.starts_with('/'))
                    .map(|(key, node)| (named(key, node, true).0, schema(node, depth + 1)))
                    .collect();
                let own = json!({"type":"object","properties":own});
                out = if out.get("$ref").is_some() || out.get("allOf").is_some() {
                    json!({"allOf":[out, own]})
                } else {
                    own
                };
            }
            if let Some(first) = fields.get("enum").filter(|v| v.is_array()) {
                out["enum"] = first.clone();
            }
            out
        }
        _ => json!({"type":"string"}),
    }
}

fn named_type(name: &str) -> Value {
    let name = name.trim().trim_end_matches('?');
    if let Some(item) = name.strip_suffix("[]") {
        return json!({"type":"array","items":named_type(item.trim_matches(['(', ')']))});
    }
    match name {
        "string" | "number" | "integer" | "boolean" | "object" | "array" => json!({"type":name}),
        "date-only" | "time-only" | "datetime-only" | "datetime" | "date" => {
            json!({"type":"string"})
        }
        "any" | "nil" | "file" => json!({"type":"object"}),
        // The first choice stands for a union, and the first parent for several.
        name if name.contains(['|', ',']) => named_type(
            name.split(['|', ','])
                .next()
                .unwrap_or_default()
                .trim_matches(['(', ' ']),
        ),
        name => {
            let name = name.replace('~', "~0").replace('/', "~1");
            json!({"$ref":format!("#/components/schemas/{name}")})
        }
    }
}

/// An example is a value, or the text of one.
pub(super) fn example(node: &Value) -> Option<Value> {
    let first = || entries(&node["examples"]).first().map(|(_, v)| *v);
    let example = node.get("example").or_else(first)?;
    let example = example.get("value").unwrap_or(example);
    // One in another file was not read.
    if example.is_null() {
        return None;
    }
    Some(match example {
        Value::String(text) => serde_json::from_str(text).unwrap_or_else(|_| example.clone()),
        other => other.clone(),
    })
}
