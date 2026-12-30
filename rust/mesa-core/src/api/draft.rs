//! One detached collection per checkout. HEAD supplies the comparison, never request values.
use serde_json::{Value, json};
use std::collections::BTreeMap;

use super::{Collection, Request, import};
use crate::cli::output::Failure;
use crate::git::command;
use crate::projects::files;
use crate::shared::hash::sha256;

const MAX_FILE: usize = 8 << 20;
const MAX_FILES: usize = 4;

fn spec(path: &str) -> bool {
    let name = path
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    name.rsplit_once('.').is_some_and(|(stem, ext)| {
        matches!(ext, "json" | "yaml" | "yml")
            && stem
                .split(['.', '-', '_'])
                .any(|part| matches!(part, "openapi" | "swagger"))
    })
}

fn operations(text: &str, key: &str, warnings: &mut Vec<String>) -> Result<Vec<Request>, String> {
    let (doc, _) = import::document(text).map_err(|_| "Expected OpenAPI 3 JSON or YAML.")?;
    Ok(import::openapi::collection(&doc, warnings, Some(key))?.requests)
}

pub(super) fn prepare(checkout: Value, input: Option<&[u8]>) -> Result<Value, Failure> {
    // The desktop already reads Git status for the session's branch indicator.
    let status: Value = match input.filter(|bytes| !bytes.is_empty()) {
        Some(bytes) => serde_json::from_slice(bytes)
            .map_err(|_| Failure::usage("Expected Git changes on stdin."))?,
        None => command::status(checkout.clone())
            .ok_or_else(|| Failure::internal("Could not read Git status."))?,
    };
    let changes = status["changes"]
        .as_array()
        .ok_or_else(|| Failure::usage("Expected Git changes on stdin."))?;
    let mut warnings = vec![];
    let mut sources = vec![];
    let mut documents = vec![];
    for change in changes {
        let Some(path) = change["path"].as_str().filter(|p| spec(p)) else {
            continue;
        };
        if sources.len() == MAX_FILES {
            warnings.push("Only the first four changed OpenAPI files were checked.".into());
            break;
        }
        let deleted = change["index"] == "D" || change["workingTree"] == "D";
        let mut source = json!({"path":path,"deleted":deleted});
        let text = if change["conflicted"] == true {
            warnings.push(format!(
                "{path} has merge conflicts. Resolve them before refreshing."
            ));
            None
        } else if deleted {
            Some(String::new())
        } else {
            match files::read_at_most(checkout.clone(), path, None, MAX_FILE) {
                Some(Ok(mut file)) => {
                    source["revision"] = file["revision"].take();
                    match file["text"].take() {
                        Value::String(text) => Some(text),
                        _ => None,
                    }
                }
                _ => {
                    warnings.push(format!(
                        "Cannot read {path}. Use a regular UTF-8 file up to 8 MiB."
                    ));
                    None
                }
            }
        };
        sources.push(source);
        if let Some(text) = text {
            documents.push((path, change, deleted, text));
        }
    }
    let root = checkout["path"].as_str().unwrap_or_default();
    let head = command::said(root, &["rev-parse", "--verify", "--quiet", "HEAD"])
        .ok()
        .flatten();
    let identity = json!([checkout["project"], root]);
    let key = format!("openapi:{}", sha256(identity.to_string().as_bytes()));
    let revision = sha256(
        json!([key, head, status["branch"], changes, sources, warnings])
            .to_string()
            .as_bytes(),
    );
    if status["known"] == revision {
        return Ok(json!({"unchanged":true}));
    }
    let mut previous = BTreeMap::new();
    let mut requests = Vec::new();
    let mut owners = BTreeMap::new();
    let mut compared = vec![];
    for (path, change, deleted, text) in documents {
        if !deleted {
            let mut notes = vec![];
            match operations(&text, &key, &mut notes) {
                Ok(rows) => {
                    if rows.is_empty() {
                        warnings.push(format!("No supported HTTP operations in {path}."));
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
        compared.push(path);
        let old_path = change["oldPath"]
            .as_str()
            .filter(|path| spec(path))
            .unwrap_or(path);
        if change["index"] != "?" && change["index"] != "A" {
            let old = files::head(checkout.clone(), old_path)
                .ok()
                .and_then(|file| operations(file["text"].as_str()?, &key, &mut vec![]).ok());
            match old {
                Some(rows) => previous.extend(rows.into_iter().map(|r| (r.id.clone(), json!(r)))),
                None => warnings.push(format!("Could not compare {old_path} with HEAD.")),
            }
        }
    }
    let mut created = 0;
    let mut changed = 0;
    for request in &requests {
        match previous.remove(&request.id) {
            None => created += 1,
            Some(old) if old != json!(request) => changed += 1,
            _ => (),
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
        "revision":revision, "compared":compared, "warnings":warnings, "created":created, "changed":changed,
        "retired": previous.keys().collect::<Vec<_>>(),
    }))
}
