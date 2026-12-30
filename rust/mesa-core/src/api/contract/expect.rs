//! What an OpenAPI contract promises for one operation: its status and the JSON shape of its answer.
use serde::Deserialize;
use serde_json::Value;

use super::snapshot::Snapshot;
use crate::api::investigate::{parameter, parts};
use crate::api::model::openapi_method;
use crate::api::{Check, JsonType, Response, import::openapi};
use crate::cli::output::Failure;

const LIMIT: usize = 40;
const DEPTH: usize = 4;
// Bounds circular allOf parts, which stay at one depth.
const VISITS: usize = 256;

/// The operation a request calls, in a contract inside its checkout.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::api) struct Target {
    file: String,
    method: String,
    url: String,
}

#[derive(Default)]
pub(in crate::api) struct Promise {
    pub checks: Vec<Check>,
    /// Why the contract says nothing of this response.
    pub note: Option<String>,
}

pub(in crate::api) fn same_path(pattern: &str, actual: &str) -> bool {
    let mut parts = actual.trim_end_matches('/').split('/');
    pattern.split('/').all(|part| {
        parts
            .next()
            .is_some_and(|v| v == part || (!v.is_empty() && parameter(part)))
    }) && parts.next().is_none()
}

/// The operation that answers `path`, an exact route before one with parameters.
pub(in crate::api) fn operation<'a>(doc: &'a Value, method: &str, path: &str) -> Option<&'a Value> {
    doc["paths"]
        .as_object()?
        .iter()
        .filter_map(|(key, item)| {
            let op = &item[method];
            if !key.starts_with('/') || !op.is_object() {
                return None;
            }
            let pattern = openapi::route(doc, item, op, key)?;
            let pattern = pattern.trim_end_matches('/');
            same_path(pattern, path).then_some((pattern == path, op))
        })
        .max_by_key(|(exact, _)| *exact)
        .map(|(_, op)| op)
}

pub(in crate::api) fn expect(
    root: &str,
    target: &Target,
    response: &Response,
) -> Result<Promise, Failure> {
    let snapshot = Snapshot::load(root, &target.file, None)?;
    let doc = snapshot.document(&target.file);
    if !doc["openapi"].as_str().is_some_and(|v| v.starts_with("3.")) {
        return Err(Failure::usage("Choose an OpenAPI 3 specification."));
    }
    let silent = |note: String| Promise {
        checks: vec![],
        note: Some(note),
    };
    let method = target.method.to_ascii_lowercase();
    let path = parts(&target.url).1.trim_end_matches('/');
    let Some(op) = openapi_method(&method)
        .then(|| operation(doc, &method, path))
        .flatten()
    else {
        return Ok(silent(
            "The contract lists no matching operation for this route.".into(),
        ));
    };
    let status = response.status.to_string();
    let class = format!("{}XX", &status[..1]);
    let Some((key, answer)) = [status.as_str(), class.as_str(), "default"]
        .into_iter()
        .find_map(|key| Some((key, op["responses"].get(key)?)))
    else {
        return Ok(silent(format!(
            "The contract does not document HTTP {status} for this route."
        )));
    };
    let mut walk = Walk {
        snapshot: &snapshot,
        body: serde_json::from_str(&response.body).unwrap_or_default(),
        checks: vec![],
        visits: 0,
    };
    if key != "default" {
        walk.checks.push(Check::Status(response.status));
    }
    let (file, answer, _) = snapshot.resolve(&target.file, answer)?;
    let schema = answer["content"].as_object().and_then(|content| {
        content.iter().find_map(|(mime, media)| {
            let mime = mime.split(';').next().unwrap_or_default().trim();
            (mime == "application/json" || mime.ends_with("+json")).then(|| media.get("schema"))?
        })
    });
    if let Some(schema) = schema {
        walk.schema(&file, schema, String::new(), 0)?;
    }
    Ok(Promise {
        checks: walk.checks,
        note: None,
    })
}

struct Walk<'a> {
    snapshot: &'a Snapshot,
    body: Value,
    checks: Vec<Check>,
    visits: usize,
}

impl Walk<'_> {
    // Only what every answer must hold: an optional field or a choice of schemas proves nothing.
    fn schema(
        &mut self,
        file: &str,
        node: &Value,
        pointer: String,
        depth: usize,
    ) -> Result<(), Failure> {
        self.visits += 1;
        if self.visits > VISITS || self.checks.len() >= LIMIT {
            return Ok(());
        }
        let snapshot = self.snapshot;
        let (file, node, _) = snapshot.resolve(file, node)?;
        if node["writeOnly"] == true {
            return Ok(());
        }
        let parts = node["allOf"].as_array();
        let kind = match &node["type"] {
            Value::String(name) if node["nullable"] != true => named(name),
            Value::Null if node["properties"].is_object() && node["nullable"] != true => {
                Some(JsonType::Object)
            }
            _ => None,
        };
        if let Some(r#type) = kind {
            self.checks.push(Check::JsonType {
                pointer: pointer.clone(),
                r#type,
            });
        } else if parts.is_none() && !pointer.is_empty() {
            self.checks.push(Check::JsonPointer(pointer.clone()));
        }
        for part in parts.into_iter().flatten() {
            self.schema(&file, part, pointer.clone(), depth)?;
        }
        if depth >= DEPTH {
            return Ok(());
        }
        match kind {
            Some(JsonType::Object) => {
                for name in node["required"].as_array().into_iter().flatten() {
                    let Some(name) = name.as_str() else { continue };
                    let at = format!("{pointer}/{}", name.replace('~', "~0").replace('/', "~1"));
                    match node["properties"].get(name) {
                        Some(field) => self.schema(&file, field, at, depth + 1)?,
                        None => self.checks.push(Check::JsonPointer(at)),
                    }
                }
            }
            // An empty list is valid, so its first item is checked only when there is one.
            Some(JsonType::Array) => {
                let first = format!("{pointer}/0");
                if let Some(items) = node.get("items")
                    && self.body.pointer(&first).is_some()
                {
                    self.schema(&file, items, first, depth + 1)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn named(name: &str) -> Option<JsonType> {
    Some(match name {
        "object" => JsonType::Object,
        "array" => JsonType::Array,
        "string" => JsonType::String,
        "integer" | "number" => JsonType::Number,
        "boolean" => JsonType::Boolean,
        "null" => JsonType::Null,
        _ => return None,
    })
}
