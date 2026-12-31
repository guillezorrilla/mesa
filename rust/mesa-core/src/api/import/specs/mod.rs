//! API descriptions other than OpenAPI. RAML and Smithy become an OpenAPI document that one reader
//! imports. An AsyncAPI channel becomes a request of the client that speaks its protocol.
mod asyncapi;
mod raml;
mod smithy;
#[cfg(test)]
mod tests;

use super::linked::Files;
use super::{EXPANSION_LIMIT, Import, UNSUPPORTED, Value, document, openapi, text, warn};
use serde_json::{Map, json};
use std::collections::HashMap;

type Object = Map<String, Value>;

/// None when the text is no such description.
pub(super) fn read(
    source: &str,
    file: &str,
    files: &Files,
    preview: &mut Import,
) -> Option<Result<(), String>> {
    if source.starts_with("#%RAML") {
        let read = raml::read(source, file, files, &mut preview.warnings);
        return Some(read.and_then(|doc| add(doc, preview)));
    }
    smithy::idl::written(source).then(|| {
        add(
            smithy::read(&smithy::idl::parse(source)?, preview)?,
            preview,
        )
    })
}

/// None when the parsed document is no such description.
pub(super) fn read_parsed(
    doc: &Value,
    file: &str,
    files: &Files,
    preview: &mut Import,
) -> Option<Result<(), String>> {
    if doc["asyncapi"].is_string() {
        return Some(asyncapi::read(&files.joined(doc, file), preview));
    }
    (doc["smithy"].is_string() && doc["shapes"].is_object())
        .then(|| add(smithy::read(doc, preview)?, preview))
}

/// Smithy files that make one model together. The first with a service holds the collection.
pub(super) fn assemble(files: &Files) -> HashMap<String, Result<Import, String>> {
    let mut found = HashMap::new();
    for (names, model) in smithy::idl::models(files.all()) {
        let Ok(model) = model else {
            // Unrelated files can repeat a name. Each is then read alone.
            continue;
        };
        let serves = |name: &&&str| {
            files
                .all()
                .any(|(file, text)| file == **name && text.contains("\nservice "))
        };
        let holder = names.iter().find(serves).unwrap_or(&names[0]);
        let mut preview = Import::default();
        let read = smithy::read(&model, &mut preview).and_then(|doc| add(doc, &mut preview));
        for name in &names {
            if name != holder {
                found.insert((*name).to_owned(), Ok(part(holder)));
            }
        }
        found.insert((*holder).to_owned(), read.map(|()| preview));
    }
    found
}

/// What stands for a file that another one took in.
pub(super) fn part(by: &str) -> Import {
    Import {
        source_kind: Some("Part".into()),
        warnings: vec![format!("Read as part of {by}.")],
        ..Default::default()
    }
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
