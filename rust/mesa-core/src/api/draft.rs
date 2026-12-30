//! One detached collection per checkout. HEAD supplies the comparison, never request values.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod reconcile;
mod routes;
mod sources;

use sources::spec;

use super::{Collection, Request, import};
use crate::cli::output::Failure;
use crate::git::command;
use crate::projects::files;
use crate::shared::hash::sha256;

// The ID remains reserved when the user detaches a draft and removes its origin.
const PREFIX: &str = "openapi:";

pub(super) fn owns_id(id: &str) -> bool {
    id.starts_with(PREFIX)
}

fn operations(
    path: &str,
    text: &str,
    key: &str,
    warnings: &mut Vec<String>,
) -> Result<Vec<Request>, String> {
    if routes::supported(path) {
        if text.len() > sources::CODE_LIMIT {
            return Err("Route file exceeds 512 KiB.".into());
        }
        return routes::operations(path, text, key, warnings);
    }
    let (doc, _) = import::document(text).map_err(|_| "Expected OpenAPI 3 JSON or YAML.")?;
    Ok(import::openapi::collection(&doc, warnings, Some(key))?.requests)
}

pub(super) fn prepare(
    checkout: Value,
    input: Option<&[u8]>,
    library: &super::Library,
) -> Result<Value, Failure> {
    // The desktop already reads Git status for the session's branch indicator.
    let status: Value = match input.filter(|bytes| !bytes.is_empty()) {
        Some(bytes) => serde_json::from_slice(bytes)
            .map_err(|_| Failure::usage("Expected Git changes on stdin."))?,
        None => command::status(checkout.clone())
            .ok_or_else(|| Failure::internal("Could not read Git status."))?,
    };
    if let Some(input) = status.get("resolve") {
        return reconcile::resolve(input);
    }
    let changes = status["changes"]
        .as_array()
        .ok_or_else(|| Failure::usage("Expected Git changes on stdin."))?;
    if let Some(target) = status.get("checkout")
        && (target["project"] != checkout["project"] || target["path"] != checkout["path"])
    {
        return Err(Failure::usage("Git changes belong to another checkout."));
    }
    let root = checkout["path"].as_str().unwrap_or_default();
    let identity = json!([checkout["project"], root]);
    let key = format!("{PREFIX}{}", sha256(identity.to_string().as_bytes()));
    let linked = library
        .workspaces
        .iter()
        .flat_map(|w| &w.collections)
        .find(|c| c.id == key)
        .and_then(|c| c.origin.as_ref());
    let mut tracked = linked.map(|o| o.owners.clone()).unwrap_or_default();
    let prefix = format!("{key}:");
    if let Some(owners) = status["owners"].as_object() {
        for (id, file) in owners {
            if id.starts_with(&prefix)
                && let Some(path) = file.as_str()
            {
                tracked.insert(id.clone(), path.to_owned());
            }
        }
    }
    let watched: BTreeSet<_> = tracked.values().map(String::as_str).collect();
    let mut warnings = vec![];
    let mut sources = sources::read(&checkout, changes, &watched, &mut warnings);
    let head = if sources.is_empty() {
        None
    } else {
        command::said(root, &["rev-parse", "--verify", "--quiet", "HEAD"])
            .ok()
            .flatten()
    };
    let revision = sha256(
        json!([
            key,
            head,
            status["branch"],
            changes,
            library.revision,
            tracked,
            sources,
            warnings
        ])
        .to_string()
        .as_bytes(),
    );
    if status["known"] == revision {
        return Ok(json!({"unchanged":true}));
    }
    let mut previous = BTreeMap::new();
    let mut requests = Vec::new();
    let mut owners = BTreeMap::new();
    let mut compared = BTreeSet::new();
    let mut relevant = BTreeSet::new();
    for source in &sources {
        let path = source.path;
        let change = source.change;
        if spec(path) || watched.contains(path) {
            relevant.insert(path);
        }
        let Some(text) = &source.text else { continue };
        if !source.deleted {
            let mut notes = vec![];
            match operations(path, text, &key, &mut notes) {
                Ok(rows) => {
                    if rows.is_empty() && spec(path) {
                        warnings.push(format!("No supported HTTP operations in {path}."));
                    }
                    if !rows.is_empty() {
                        relevant.insert(path);
                    }
                    for request in rows {
                        if let std::collections::btree_map::Entry::Vacant(owner) =
                            owners.entry(request.id.clone())
                        {
                            owner.insert(path);
                            requests.push(request);
                        } else {
                            import::warn(&mut notes, "Skipped duplicate operations.");
                        }
                    }
                }
                Err(error) => {
                    warnings.push(format!("{path} - {error}"));
                    continue;
                }
            }
            warnings.extend(notes.into_iter().map(|note| format!("{path} - {note}")));
        }
        compared.insert(path);
        let old_path = change["oldPath"]
            .as_str()
            .filter(|p| spec(p) || routes::supported(p))
            .unwrap_or(path);
        if change.is_null() {
            continue;
        }
        if change["index"] != "?" && change["index"] != "A" {
            let old = files::head(checkout.clone(), old_path)
                .ok()
                .and_then(|file| {
                    operations(old_path, file["text"].as_str()?, &key, &mut vec![]).ok()
                });
            match old {
                Some(rows) => {
                    if !rows.is_empty() {
                        relevant.insert(path);
                    }
                    for row in rows {
                        let version = sha256(json!(row).to_string().as_bytes());
                        previous.entry(row.id).or_insert(version);
                    }
                }
                None => warnings.push(format!("Could not compare {old_path} with HEAD.")),
            }
        }
    }
    sources.retain(|s| relevant.contains(s.path));
    let clean: BTreeSet<_> = sources
        .iter()
        .filter(|s| s.change.is_null())
        .map(|s| s.path)
        .collect();
    let mut versions = BTreeMap::new();
    let mut baselines = BTreeMap::new();
    let mut created = 0;
    let mut changed = 0;
    for request in &requests {
        let version = sha256(json!(request).to_string().as_bytes());
        match previous.remove(&request.id) {
            None if clean.contains(owners[&request.id]) && tracked.contains_key(&request.id) => {
                if linked
                    .and_then(|o| o.accepted.get(&request.id))
                    .is_some_and(|v| v != &version)
                {
                    changed += 1;
                }
            }
            None => created += 1,
            Some(old) if old != version => changed += 1,
            _ => (),
        }
        baselines.insert(request.id.clone(), reconcile::baseline(request));
        versions.insert(request.id.clone(), version);
    }
    let mut retired: BTreeSet<_> = previous.into_keys().collect();
    for (id, path) in &tracked {
        if compared.contains(path.as_str()) && !owners.contains_key(id) {
            retired.insert(id.clone());
        }
    }
    let collection = Collection {
        origin: None,
        authorization: Default::default(),
        source: None,
        postman_id: None,
        id: key,
        name: format!(
            "{} / {}",
            checkout["project"].as_str().unwrap_or_default(),
            std::path::Path::new(root)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
        ),
        description: String::new(),
        requests,
        variables: vec![],
    };
    Ok(json!({
        "collection":collection, "sources":sources, "owners":owners, "head":head,
        "revision":revision, "versions":versions, "compared":compared, "warnings":warnings, "created":created, "changed":changed,
        "retired": retired, "baselines": baselines,
    }))
}
