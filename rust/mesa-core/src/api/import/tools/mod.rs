//! Exports of other API tools, rewritten as Postman collections so one reader clears credentials,
//! keeps bodies and refuses scripts. Nothing is run or fetched.
mod hoppscotch;
mod insomnia;
mod jmeter;
mod shape;
mod soapui;
#[cfg(test)]
mod tests;
mod thunder;
mod xml;

use super::{Budget, Import, Value, postman, text, warn};
use serde_json::{Map, json};
use shape::{
    collection, finish, fits, headers, plain, raw_body, rewrite, row, script, sign_in, status_code,
    status_test, variables,
};

/// What one export holds, in Postman's shape.
#[derive(Default)]
struct Found {
    collections: Vec<Value>,
    environments: Vec<Value>,
    /// Parts Mesa has no place for, by kind.
    omitted: Vec<(&'static str, usize)>,
    budget: Budget,
    /// Why reading stopped early.
    over: Option<String>,
}

/// A list of parents can nest without end, as no parser limits it.
const DEEPEST: usize = 100;
const DEEP: &str = "This export has folders nested too deeply.";

type Read = Result<Found, String>;

impl Found {
    fn omit(&mut self, kind: &'static str, count: usize) {
        if count > 0 {
            self.omitted.push((kind, count));
        }
    }
}

/// None when no known tool wrote this document.
pub(super) fn read(doc: &Value, preview: &mut Import) -> Option<Result<(), String>> {
    let found = insomnia::read(doc)
        .or_else(|| thunder::read(doc))
        .or_else(|| hoppscotch::read(doc))?;
    Some(found.and_then(|found| add(found, preview)))
}

/// A SoapUI, ReadyAPI or JMeter file.
pub(super) fn read_xml(source: &str, preview: &mut Import) -> Result<(), String> {
    let package = xml::parse(source)?;
    let root = xml::root(&package)?;
    let found = match root.name().local_part() {
        "soapui-project" => soapui::read(root),
        "jmeterTestPlan" => jmeter::read(root),
        _ => Err(super::UNSUPPORTED.into()),
    }?;
    add(found, preview)
}

fn add(found: Found, preview: &mut Import) -> Result<(), String> {
    if let Some(over) = found.over {
        return Err(over);
    }
    preview.source_kind = Some("Collection".into());
    for mut doc in found.collections {
        identify(&mut doc);
        let collection = postman::collection(&doc, preview)?;
        preview.collections.push(collection);
    }
    for doc in found.environments {
        preview.environments.push(super::Environment {
            postman_id: postman::identity(&doc["id"]),
            id: super::id()?,
            name: doc["name"]
                .as_str()
                .unwrap_or("Imported environment")
                .into(),
            variables: postman::pairs(
                &doc["values"],
                &mut preview.warnings,
                &mut preview.unsupported,
            ),
        });
    }
    for (kind, count) in found.omitted {
        *preview.unsupported.entry(kind.into()).or_default() += count;
        warn(
            &mut preview.warnings,
            "Some parts of this export have no place in Mesa. The report counts them by kind.",
        );
    }
    Ok(())
}

/// Importing the same file again must match what it made before, also when the tool keeps no IDs.
fn identify(doc: &mut Value) {
    fn walk(items: &mut Value, above: &str) {
        let mut seen = std::collections::HashMap::<String, usize>::new();
        for item in items.as_array_mut().into_iter().flatten() {
            let name = format!("{above}/{}", text(&item["name"]));
            let nth = seen.entry(name.clone()).or_default();
            *nth += 1;
            if item["item"].is_array() {
                walk(&mut item["item"], &format!("{name}#{nth}"));
            } else if text(&item["id"]).is_empty() {
                item["id"] = json!(format!("{name}#{nth}"));
            }
        }
    }
    let name = text(&doc["info"]["name"]).to_owned();
    if text(&doc["info"]["_postman_id"]).is_empty() {
        doc["info"]["_postman_id"] = json!(name);
    }
    walk(&mut doc["item"], &name);
}
