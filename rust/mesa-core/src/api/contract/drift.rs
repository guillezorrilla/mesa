//! Only route templates, methods and response codes cross into generated artifacts.
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::snapshot::Snapshot;
use crate::api::model::openapi_method;
use crate::cli::output::Failure;
use crate::decisions::guardrail::patterns::secret_in;

#[derive(Default)]
pub(super) struct Operation {
    pub responses: BTreeSet<String>,
    required: BTreeSet<(String, String)>,
    body: bool,
    fields: BTreeSet<String>,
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
        let (_, param) = snapshot.resolve(file, row)?;
        let key = (name(&param["in"])?, name(&param["name"])?);
        if param["required"] == true || key.0 == "path" {
            op.required.insert(key);
        } else {
            op.required.remove(&key);
        }
    }
    Ok(())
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
        let (source, item) = snapshot.resolve(spec, entry)?;
        for (method, raw) in item.as_object().ok_or_else(invalid)? {
            if !openapi_method(method) {
                continue;
            }
            let (file, node) = snapshot.resolve(&source, raw)?;
            if !node.is_object() {
                return Err(invalid());
            }
            let label = format!("{} {path}", method.to_ascii_uppercase());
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
            let mut op = Operation::default();
            parameters(snapshot, &source, item, &mut op)?;
            parameters(snapshot, &file, node, &mut op)?;
            if let Some(body) = node.get("requestBody") {
                let (origin, body) = snapshot.resolve(&file, body)?;
                op.body = body["required"] == true;
                let (_, schema) =
                    snapshot.resolve(&origin, &body["content"]["application/json"]["schema"])?;
                if let Some(fields) = schema["required"].as_array() {
                    if fields.len() > 256 {
                        return Err(invalid());
                    }
                    for field in fields {
                        op.fields.insert(name(field)?);
                    }
                }
            }
            if let Some(responses) = node["responses"].as_object() {
                for status in responses.keys() {
                    if status == "default"
                        || (status.len() == 3
                            && matches!(status.as_bytes()[0], b'1'..=b'5')
                            && (status.bytes().all(|b| b.is_ascii_digit())
                                || status.ends_with("XX")))
                    {
                        op.responses.insert(status.clone());
                    }
                }
            }
            if op.responses.is_empty() {
                lint.push(format!("{label} has no valid response codes."));
            }
            routes.insert(label, op);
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

pub(super) fn breaking(before: &Routes, after: &Routes) -> Vec<String> {
    let mut changes = Vec::new();
    for (label, old) in before {
        let Some(new) = after.get(label) else {
            changes.push(format!("Removed {label}"));
            continue;
        };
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
    }
    changes
}
