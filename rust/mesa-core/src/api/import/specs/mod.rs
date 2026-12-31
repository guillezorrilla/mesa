//! API descriptions other than OpenAPI. RAML and Smithy become an OpenAPI document that one reader
//! imports. An AsyncAPI channel becomes a request of the client that speaks its protocol.
mod asyncapi;
mod raml;
mod smithy;
#[cfg(test)]
mod tests;

use super::{EXPANSION_LIMIT, Import, UNSUPPORTED, Value, document, openapi, text, warn};
use serde_json::{Map, json};

type Object = Map<String, Value>;

/// None when the text is no such description.
pub(super) fn read(source: &str, preview: &mut Import) -> Option<Result<(), String>> {
    if source.starts_with("#%RAML") {
        let read = raml::read(source, &mut preview.warnings);
        return Some(read.and_then(|doc| add(doc, preview)));
    }
    smithy::idl::written(source).then(|| {
        let model = smithy::idl::parse(source)?;
        add(smithy::read(&model, &mut preview.warnings)?, preview)
    })
}

/// None when the parsed document is no such description.
pub(super) fn read_parsed(doc: &Value, preview: &mut Import) -> Option<Result<(), String>> {
    if doc["asyncapi"].is_string() {
        return Some(asyncapi::read(doc, preview));
    }
    (doc["smithy"].is_string() && doc["shapes"].is_object())
        .then(|| add(smithy::read(doc, &mut preview.warnings)?, preview))
}

fn add(doc: Value, preview: &mut Import) -> Result<(), String> {
    preview.source_kind = Some("Collection".into());
    let collection = openapi::import(&doc, &mut preview.warnings)?;
    if collection.requests.is_empty() {
        return Err("No HTTP operations in this definition.".into());
    }
    preview.collections.push(collection);
    Ok(())
}
