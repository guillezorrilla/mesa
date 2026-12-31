//! Read definitions into a detached preview. No script runs, and only files chosen together are linked.
use super::{Collection, Environment, Import, Pair, Request, Settings};
use crate::decisions::guardrail::patterns::secret_in;
use crate::shared::{formats::yaml, state};
use serde_json::Value;

mod archive;
pub(super) mod batch;
mod curl;
mod events;
pub(super) mod index;
mod linked;
pub(super) mod openapi;
pub(super) mod plan;
mod postman;
mod specs;
#[cfg(test)]
mod tests;
mod tools;

const UNSUPPORTED: &str = "Expected a cURL command, Postman v2 collection, globals or environment in JSON, an OpenAPI, RAML, Smithy or AsyncAPI definition, or an export from Insomnia, Hoppscotch, Thunder Client, SoapUI, ReadyAPI or JMeter.";

const SOURCE_LIMIT: usize = 8 << 20;
const EXPANSION_LIMIT: usize = 8 << 20;
pub(super) const REQUEST_LIMIT: usize = 10_000;

// Charge repeated fields before constructing them. A small source can reuse a
// long server URL or folder path in thousands of otherwise tiny requests.
#[derive(Default)]
struct Budget {
    requests: usize,
    bytes: usize,
}

impl Budget {
    fn request(&mut self, bytes: usize) -> Result<(), String> {
        self.requests += 1;
        self.bytes += bytes;
        if self.requests > REQUEST_LIMIT || self.bytes > EXPANSION_LIMIT {
            return Err("Import expands beyond 10000 requests or 8 MiB of generated paths. Split the definition.".into());
        }
        Ok(())
    }
}

pub(super) fn document(input: &str) -> Result<(Value, bool), String> {
    if input.len() > SOURCE_LIMIT {
        return Err("Import a definition up to 8 MiB.".into());
    }
    let input = input.trim_start_matches('\u{feff}');
    let json = serde_json::from_str::<Value>(input).ok();
    let is_json = json.is_some();
    let doc = json.or_else(|| yaml::parse(input)).ok_or(UNSUPPORTED)?;
    Ok((doc, is_json))
}

pub fn parse(input: &str) -> Result<Import, String> {
    read_in(input, "", &linked::Files::default())
}

/// One file of an import, which can name the others.
fn read_in(input: &str, file: &str, files: &linked::Files) -> Result<Import, String> {
    let mut preview = definition(input, file, files)?;
    for collection in &mut preview.collections {
        let mut names: std::collections::HashSet<String> =
            super::store::credential_names(&collection.requests)
                .into_iter()
                .map(str::to_owned)
                .collect();
        for request in &collection.requests {
            if let Some((_, query)) = request
                .url
                .split('#')
                .next()
                .unwrap_or_default()
                .split_once('?')
            {
                super::store::query_credentials(query, &mut names)
                    .map_err(|_| "Remove credentials from the request URL.")?;
            }
        }
        for row in &mut collection.variables {
            if names.contains(row.key.trim()) && !row.value.is_empty() && !placeholder(&row.value) {
                warn(&mut preview.warnings, postman::CLEARED);
                row.value.clear();
                row.enabled = false;
            }
        }
        preview.credential_variables.extend(names);
    }
    Ok(preview)
}

fn definition(input: &str, file: &str, files: &linked::Files) -> Result<Import, String> {
    let source = input.trim_start_matches('\u{feff}').trim_start();
    if source.split_ascii_whitespace().next() == Some("curl") {
        if input.len() > SOURCE_LIMIT {
            return Err("Import a definition up to 8 MiB.".into());
        }
        return curl::parse(source);
    }
    let mut preview = Import::default();
    if source.starts_with('<') {
        tools::read_xml(source, &mut preview)?;
        return Ok(preview);
    }
    if let Some(read) = specs::read(source, file, files, &mut preview) {
        return read.map(|()| preview);
    }
    let (doc, is_json) = document(input)?;
    if let Some(read) = specs::read_parsed(&doc, file, files, &mut preview) {
        return read.map(|()| preview);
    }
    if let Some(read) = tools::read(&doc, &mut preview) {
        return read.map(|()| preview);
    }
    if is_json && let Some(handoff) = super::sharing::preview(&doc) {
        return handoff;
    }
    // Authorized responses saved to disk use an envelope around a single definition.
    let doc = if is_json && doc["collection"]["info"].is_object() {
        &doc["collection"]
    } else if is_json && doc["environment"]["values"].is_array() {
        &doc["environment"]
    } else {
        &doc
    };
    let warnings = &mut preview.warnings;
    if doc.get("openapi").is_some() || doc.get("swagger").is_some() {
        let joined = files.joined(doc, file);
        preview
            .collections
            .push(openapi::import(&joined, warnings)?);
    } else if is_json && doc["info"].is_object() && doc["item"].is_array() {
        if let Some(schema) = doc["info"].get("schema")
            && !["/v2.0.", "/v2.1."]
                .iter()
                .any(|v| text(schema).contains(v))
        {
            return Err(UNSUPPORTED.into());
        }
        preview.source_kind = Some("Collection".into());
        let collection = postman::collection(doc, &mut preview)?;
        preview.collections.push(collection);
    } else if is_json
        && doc["values"].is_array()
        && (doc["_postman_variable_scope"] == "environment"
            || doc["_postman_variable_scope"] == "globals"
            || (doc["name"].is_string() && doc["_postman_variable_scope"].is_null()))
    {
        let globals = doc["_postman_variable_scope"] == "globals";
        preview.source_kind = Some(if globals { "Globals" } else { "Environment" }.into());
        if globals {
            warn(
                warnings,
                "Globals become an environment. Review active overrides before sending.",
            );
        }
        preview.environments.push(Environment {
            postman_id: postman::identity(&doc["id"]),
            id: id()?,
            name: doc["name"]
                .as_str()
                .unwrap_or(if globals {
                    "Globals"
                } else {
                    "Imported environment"
                })
                .into(),
            variables: postman::pairs(&doc["values"], warnings, &mut preview.unsupported),
        });
    } else if is_json {
        index::read(doc, &mut preview)?;
    } else {
        return Err(UNSUPPORTED.into());
    }
    Ok(preview)
}

pub(super) fn id() -> Result<String, String> {
    state::uuid().ok_or_else(|| "Could not generate an import ID.".into())
}

fn text(value: &Value) -> &str {
    value
        .as_str()
        .or_else(|| value["content"].as_str())
        .unwrap_or_default()
}

pub(super) fn warn(warnings: &mut Vec<String>, message: &str) {
    if !warnings.iter().any(|w| w == message) {
        warnings.push(message.into());
    }
}

use super::{sensitive, store::placeholder};

fn address(url: &str, warnings: &mut Vec<String>) -> String {
    let authority = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest)
        .trim_start_matches('/')
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    if authority.contains('@') || secret_in(url.as_bytes()).is_some() {
        warn(warnings, "Skipped a URL containing credentials.");
        return String::new();
    }
    if let Some((base, query)) = url.split_once(['?', '#'])
        && query.split(['?', '#', ';']).any(|part| {
            url::form_urlencoded::parse(part.as_bytes())
                .any(|(key, value)| sensitive(&key) && !placeholder(&value))
        })
    {
        warn(
            warnings,
            "Removed a URL query or fragment containing credentials.",
        );
        return base.into();
    }
    url.into()
}

fn contains_credentials(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.iter().any(|(key, value)| {
            sensitive(key) && !value.as_str().is_some_and(placeholder)
                || contains_credentials(value)
        }),
        Value::Array(values) => values.iter().any(contains_credentials),
        Value::String(s) => {
            secret_in(s.as_bytes()).is_some()
                || s.trim_start().to_ascii_lowercase().starts_with("bearer ")
        }
        _ => false,
    }
}
