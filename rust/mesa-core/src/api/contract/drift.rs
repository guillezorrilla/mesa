//! Compare contracts and derive synthetic JSON examples without copying values.
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::{response::Shapes, snapshot::Snapshot};
use crate::api::{import::openapi, model::openapi_method};
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns::secret_in;

#[derive(Default)]
pub(super) struct Operation {
    pub origin: (String, String),
    pub responses: BTreeSet<String>,
    pub example: Option<String>,
    pub id: Option<String>,
    /// Where each parameter goes, and its name.
    pub required: BTreeSet<(String, String)>,
    pub optional: BTreeSet<(String, String)>,
    pub body: bool,
    /// The media type of the body when it is not plain JSON.
    pub media: Option<String>,
    fields: BTreeSet<String>,
    shapes: Shapes,
}

pub(super) type Routes = BTreeMap<String, Operation>;

fn route(path: &str) -> bool {
    path.starts_with('/')
        && !path.contains("//")
        && path.len() <= 512
        && path.split('/').all(|part| {
            let name = part
                .strip_prefix('{')
                .and_then(|s| s.strip_suffix('}'))
                .map(|s| s.strip_suffix('+').unwrap_or(s))
                .unwrap_or(part);
            (!name.is_empty() || part.is_empty())
                && name.len() <= 64
                && !matches!(name, "." | "..")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
        && secret_in(path.as_bytes()).is_none()
}

fn invalid() -> Failure {
    Failure::usage("Check the OpenAPI 3 paths, operations and parameter definitions.")
}

fn name(value: &Value) -> Result<String, Failure> {
    value
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 256)
        .map(str::to_owned)
        .ok_or_else(invalid)
}

fn parameters(
    snapshot: &Snapshot,
    file: &str,
    node: &Value,
    op: &mut Operation,
) -> Result<(), Failure> {
    let Some(rows) = node.get("parameters") else {
        return Ok(());
    };
    for row in rows
        .as_array()
        .filter(|rows| rows.len() <= 256)
        .ok_or_else(invalid)?
    {
        let (_, param, _) = snapshot.resolve(file, row)?;
        let key = (name(&param["in"])?, name(&param["name"])?);
        if param["required"] == true || key.0 == "path" {
            op.optional.remove(&key);
            op.required.insert(key);
        } else {
            op.required.remove(&key);
            op.optional.insert(key);
        }
    }
    Ok(())
}

// Use the shape only. Source examples, defaults and enum values can be private.
fn sample(kind: &str) -> Value {
    match kind {
        "number" | "integer" => Value::from(1),
        "boolean" => Value::Bool(false),
        "array" => serde_json::json!([]),
        "object" => serde_json::json!({}),
        "null" => Value::Null,
        _ => Value::from("example"),
    }
}

// Only allOf unconditionally adds constraints. Do not descend into optional properties.
/// The first type listed when plain JSON is not one of them.
fn media(content: &Value) -> Option<String> {
    let content = content.as_object()?;
    if content.contains_key("application/json") {
        return None;
    }
    let part = |b: u8| b.is_ascii_alphanumeric() || b"/.+-".contains(&b);
    let first = content.keys().next()?.split(';').next()?.trim();
    (first.len() <= 100 && first.contains('/') && first.bytes().all(part))
        .then(|| first.to_ascii_lowercase())
}

fn body_example(
    snapshot: &Snapshot,
    file: &str,
    schema: &Value,
    fields: &mut BTreeSet<String>,
) -> Result<String, Failure> {
    let mut properties = Vec::new();
    let mut pending = vec![(file.to_owned(), schema)];
    let mut visited = 0;
    while let Some((file, node)) = pending.pop() {
        visited += 1;
        let (origin, node, _) = snapshot.resolve(&file, node)?;
        if visited == 1
            && let Some(kind @ ("number" | "integer" | "boolean" | "string" | "array" | "null")) =
                node["type"].as_str()
            && node.get("allOf").is_none()
            && node.get("required").is_none()
        {
            return Ok(sample(kind).to_string());
        }
        if let Some(names) = node.get("required") {
            for field in names
                .as_array()
                .filter(|list| list.len() <= 256)
                .ok_or_else(invalid)?
            {
                fields.insert(name(field)?);
            }
            if fields.len() > 256 {
                return Err(invalid());
            }
        }
        if let Some(map) = node["properties"].as_object() {
            properties.push((origin.clone(), map));
        }
        if let Some(parts) = node.get("allOf") {
            let parts = parts.as_array().ok_or_else(invalid)?;
            if visited + pending.len() + parts.len() > 256 {
                return Err(Failure::usage(
                    "Check for cyclic or oversized allOf schemas.",
                ));
            }
            pending.extend(parts.iter().map(|part| (origin.clone(), part)));
        }
    }
    // Any component can require a field or restrict its use in a request.
    let mut example = serde_json::Map::new();
    'field: for key in fields.iter() {
        if key.len() > 48
            || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || crate::api::store::sensitive(key)
            || secret_in(key.as_bytes()).is_some()
        {
            continue;
        }
        let mut kind = "string";
        for (file, map) in &properties {
            let Some(property) = map.get(key) else {
                continue;
            };
            let Ok((_, property, _)) = snapshot.resolve(file, property) else {
                continue 'field;
            };
            if property["readOnly"] == true || property["format"] == "password" {
                continue 'field;
            }
            if let Some(explicit) = property["type"].as_str() {
                kind = explicit;
            }
        }
        example.insert(key.clone(), sample(kind));
    }
    Ok(Value::Object(example).to_string())
}

pub(super) fn operations(
    snapshot: &Snapshot,
    spec: &str,
    lint: &mut Vec<String>,
) -> Result<Routes, Failure> {
    let doc = snapshot.document(spec);
    if !doc["openapi"].as_str().is_some_and(|v| v.starts_with("3.")) {
        return Err(Failure::usage("Choose an OpenAPI 3 specification."));
    }
    let mut routes = Routes::new();
    let mut ids = BTreeSet::new();
    for (path, entry) in doc["paths"].as_object().ok_or_else(invalid)? {
        if path.starts_with("x-") {
            continue;
        }
        if !route(path) {
            return Err(Failure::usage(
                "Use route templates without credentials, queries or special characters.",
            ));
        }
        let (source, item, pointer) = snapshot.resolve(spec, entry)?;
        let pointer = pointer
            .unwrap_or_else(|| format!("/paths/{}", path.replace('~', "~0").replace('/', "~1")));
        for (method, raw) in item.as_object().ok_or_else(invalid)? {
            if !openapi_method(method) {
                continue;
            }
            let (file, node, _) = snapshot.resolve(&source, raw)?;
            if !node.is_object() {
                return Err(invalid());
            }
            let effective = openapi::route(doc, item, node, path)
                .filter(|value| route(value))
                .ok_or_else(|| {
                    Failure::usage(
                        "Use an HTTP server or relative server path with a safe route prefix.",
                    )
                })?;
            let label = format!("{} {effective}", method.to_ascii_uppercase());
            match node["operationId"]
                .as_str()
                .filter(|v| !v.trim().is_empty())
            {
                None => lint.push(format!("{label} has no operation ID.")),
                Some(id) if !ids.insert(id) => {
                    lint.push(format!("{label} repeats an operation ID."))
                }
                _ => (),
            }
            let mut op = Operation {
                origin: (source.clone(), pointer.clone()),
                id: node["operationId"].as_str().map(str::to_owned),
                ..Default::default()
            };
            parameters(snapshot, &source, item, &mut op)?;
            parameters(snapshot, &file, node, &mut op)?;
            if let Some(body) = node.get("requestBody") {
                let (origin, body, _) = snapshot.resolve(&file, body)?;
                op.body = body["required"] == true;
                op.media = media(&body["content"]);
                if let Some(media) = body["content"].get("application/json") {
                    op.example = Some(body_example(
                        snapshot,
                        &origin,
                        &media["schema"],
                        &mut op.fields,
                    )?);
                }
            }
            if let Some(responses) = node["responses"].as_object() {
                for (status, answer) in responses {
                    if status == "default"
                        || (status.len() == 3
                            && matches!(status.as_bytes()[0], b'1'..=b'5')
                            && (status.bytes().all(|b| b.is_ascii_digit())
                                || status.ends_with("XX")))
                    {
                        op.responses.insert(status.clone());
                        op.shapes.add(snapshot, &file, status, answer);
                    }
                }
            }
            if op.responses.is_empty() {
                lint.push(format!("{label} has no valid response codes."));
            }
            if op.shapes.partial {
                lint.push(format!("{label} has response types checked only in part."));
            }
            if routes.insert(label, op).is_some() {
                return Err(Failure::usage("Two operations resolve to the same route."));
            }
            if routes.len() > 1000 {
                return Err(Failure::usage("Review up to 1000 operations."));
            }
        }
    }
    if routes.is_empty() {
        lint.push("No operations remain.".into());
    }
    Ok(routes)
}

pub(super) fn breaking(before: &Routes, after: &Routes, lint: &mut Vec<String>) -> Vec<String> {
    let mut changes = Vec::new();
    for (label, old) in before {
        let Some(new) = after.get(label) else {
            changes.push(format!("Removed {label}"));
            continue;
        };
        if old.shapes.partial && !new.shapes.partial {
            lint.push(format!("{label} has response types checked only in part."));
        }
        if !new.required.is_subset(&old.required) {
            changes.push(format!("{label} now requires additional parameters"));
        }
        if new.body && !old.body {
            changes.push(format!("{label} now requires a request body"));
        }
        if !new.fields.is_subset(&old.fields) {
            changes.push(format!("{label} now requires additional JSON fields"));
        }
        for status in old.responses.difference(&new.responses) {
            changes.push(format!("{label} removed response {status}"));
        }
        for status in old.shapes.widened(&new.shapes) {
            changes.push(format!("{label} response {status} changed JSON types"));
        }
    }
    changes
}
