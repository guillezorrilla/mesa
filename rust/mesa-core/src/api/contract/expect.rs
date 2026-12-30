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

pub(super) fn media_type(header: &str) -> String {
    header
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

pub(super) fn json(media_type: &str) -> bool {
    media_type == "application/json" || media_type.ends_with("+json")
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
        checks: vec![],
        visits: 0,
    };
    if key != "default" {
        walk.checks.push(Check::Status(response.status));
    }
    let (file, answer, _) = snapshot.resolve(&target.file, answer)?;
    let captured = response
        .headers
        .iter()
        .find(|h| h.key.eq_ignore_ascii_case("content-type"))
        .map(|h| media_type(&h.value));
    let schema = answer["content"].as_object().and_then(|content| {
        let mut matches = content.iter().filter(|(mime, _)| {
            let mime = media_type(mime);
            json(&mime) && captured.as_ref().is_none_or(|actual| actual == &mime)
        });
        let (_, media) = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        media.get("schema")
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
    checks: Vec<Check>,
    visits: usize,
}

impl Walk<'_> {
    fn full(&self) -> bool {
        self.visits >= VISITS || self.checks.len() >= LIMIT
    }

    // Only what every answer must hold: an optional field or a choice of schemas proves nothing.
    fn schema(
        &mut self,
        file: &str,
        node: &Value,
        pointer: String,
        depth: usize,
    ) -> Result<(), Failure> {
        if self.full() {
            return Ok(());
        }
        self.visits += 1;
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
            if self.full() {
                break;
            }
            self.schema(&file, part, pointer.clone(), depth)?;
        }
        if depth >= DEPTH {
            return Ok(());
        }
        match kind {
            Some(JsonType::Object) => {
                for name in node["required"].as_array().into_iter().flatten() {
                    if self.full() {
                        break;
                    }
                    let Some(name) = name.as_str() else { continue };
                    let at = format!("{pointer}/{}", name.replace('~', "~0").replace('/', "~1"));
                    self.schema(&file, &node["properties"][name], at, depth + 1)?;
                }
            }
            Some(JsonType::Array)
                if node["minItems"].as_u64().unwrap_or_default() > 0
                    && node["items"].is_object() =>
            {
                self.schema(&file, &node["items"], format!("{pointer}/0"), depth + 1)?;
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
