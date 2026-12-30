//! One detached collection per checkout. Git supplies the comparison, never request values.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod base;
mod reconcile;
mod routes;
mod servers;
mod sources;

use sources::spec;

use super::{Collection, Request, import};
use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::git::command;
use crate::projects::files;
use crate::sessions::window::ports;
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

fn version(request: &Request) -> String {
    sha256(json!(request).to_string().as_bytes())
}

pub(super) fn prepare(
    call: &Call,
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
    let saved = library
        .workspaces
        .iter()
        .flat_map(|w| &w.collections)
        .find(|c| c.id == key && c.origin.is_some());
    let linked = saved.and_then(|c| c.origin.as_ref());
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
    let base::Base {
        head,
        commit,
        changes,
    } = base::read(
        call,
        &checkout,
        linked.and_then(|origin| origin.head.as_deref()),
        changes,
    );
    sources::follow_renames(&changes, &mut tracked);
    let watched: BTreeSet<_> = tracked.values().map(String::as_str).collect();
    let mut warnings = vec![];
    let mut sources = sources::read(&checkout, &changes, &watched, &mut warnings);
    let fingerprint = sha256(
        json!([
            key,
            head,
            commit,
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
    let known = status["known"].as_str().unwrap_or_default();
    if known == fingerprint {
        return Ok(json!({"unchanged":true}));
    }
    let observe = |port: u16| {
        let serving = ports::serving(call, &checkout, (port != 0).then_some(port));
        let state = sha256(
            json!([serving.origins, serving.declared_unverified])
                .to_string()
                .as_bytes(),
        );
        (format!("{fingerprint}:{port}:{state}"), serving)
    };
    // The previous port is only a lookup hint. Zero watches relative URLs without a declaration.
    let hint = known
        .split_once(':')
        .filter(|(source, _)| *source == fingerprint)
        .and_then(|(_, suffix)| suffix.split_once(':'))
        .and_then(|(port, _)| port.parse::<u16>().ok());
    let observed = hint.map(observe);
    if observed
        .as_ref()
        .is_some_and(|(revision, _)| revision == known)
    {
        return Ok(json!({"unchanged":true}));
    }
    let mut previous = Vec::new();
    let mut prior_paths = BTreeMap::new();
    let mut requests = Vec::new();
    let mut owners = BTreeMap::new();
    let mut compared = BTreeSet::new();
    let mut relevant = BTreeSet::new();
    for source in &sources {
        let path = source.path;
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
        let change = source.change;
        if change.is_null() {
            continue;
        }
        let old_path = change["oldPath"]
            .as_str()
            .filter(|p| spec(p) || routes::supported(p))
            .unwrap_or(path);
        let old = files::at_commit(checkout.clone(), &commit, old_path)
            .ok()
            .and_then(|file| {
                if file["tracked"] != true {
                    return Some(vec![]);
                }
                operations(old_path, file["text"].as_str()?, &key, &mut vec![]).ok()
            });
        match old {
            Some(rows) => {
                if !rows.is_empty() {
                    relevant.insert(path);
                }
                for row in &rows {
                    prior_paths.insert(row.id.clone(), path);
                }
                previous.extend(rows);
            }
            None => warnings.push(format!(
                "Could not compare {old_path} with {}.",
                commit.get(..8).unwrap_or(&commit)
            )),
        }
    }
    // A port belongs to the collection, so changing it leaves every request as it was.
    servers::relate(&mut previous);
    let declared = servers::relate(&mut requests);
    let (revision, server, variables) =
        if let Some(port) = servers::watched_port(&requests, declared.as_deref()) {
            let (revision, serving) = observed
                .filter(|_| hint == Some(port))
                .unwrap_or_else(|| observe(port));
            let (server, variables) = servers::choose(&requests, declared, &serving, &mut warnings);
            (revision, server, variables)
        } else {
            (fingerprint, Value::Null, vec![])
        };
    let mut before = BTreeMap::new();
    for row in &previous {
        before.entry(row.id.clone()).or_insert_with(|| version(row));
    }
    sources.retain(|s| relevant.contains(s.path));
    let clean: BTreeSet<_> = sources
        .iter()
        .filter(|s| s.change.is_null())
        .map(|s| s.path)
        .collect();
    let mut versions = BTreeMap::new();
    let mut baselines = BTreeMap::new();
    let mut created = BTreeSet::new();
    let mut changed = 0;
    for request in &requests {
        let version = version(request);
        match before.remove(&request.id) {
            None if clean.contains(owners[&request.id]) && tracked.contains_key(&request.id) => {
                if linked
                    .and_then(|o| o.accepted.get(&request.id))
                    .is_some_and(|v| v != &version)
                {
                    changed += 1;
                }
            }
            None => {
                created.insert(request.id.as_str());
            }
            Some(old) if old != version => changed += 1,
            _ => (),
        }
        baselines.insert(request.id.clone(), reconcile::baseline(request));
        versions.insert(request.id.clone(), version);
    }
    let mut retired: BTreeSet<_> = before.into_keys().collect();
    for (id, path) in &tracked {
        if compared.contains(path.as_str()) && !owners.contains_key(id) {
            retired.insert(id.clone());
        }
    }
    // A route kept after retirement is now local. A saved request cannot be a move target
    // just because it was added after the branch forked.
    let saved_rows = saved.into_iter().flat_map(|c| &c.requests);
    let saved_ids: BTreeSet<_> = saved_rows.clone().map(|row| row.id.as_str()).collect();
    let mut missing = BTreeMap::new();
    for row in saved_rows.chain(&previous) {
        // Accepting a move drops the old request and its owner, but not the branch's Git baseline.
        if retired.contains(&row.id)
            && (saved.is_none()
                || saved_ids.contains(row.id.as_str())
                || tracked.contains_key(&row.id))
            && linked
                .and_then(|o| o.accepted.get(&row.id))
                .is_none_or(|v| v != "retired")
            && let Some(file) = prior_paths
                .get(&row.id)
                .copied()
                .or_else(|| tracked.get(&row.id).map(String::as_str))
            && compared.contains(file)
        {
            missing.insert(&row.id, (file, row));
        }
    }
    let moves = reconcile::moves(
        missing.into_values(),
        requests
            .iter()
            .filter(|row| created.contains(row.id.as_str()) && !saved_ids.contains(row.id.as_str()))
            .map(|row| (owners[&row.id], row)),
    );
    for id in moves.keys() {
        retired.remove(id);
    }
    changed += moves.len();
    let created = created.len() - moves.len();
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
        variables,
    };
    Ok(json!({
        "collection":collection, "sources":sources, "owners":owners, "head":head,
        "revision":revision, "versions":versions, "compared":compared, "warnings":warnings, "created":created, "changed":changed,
        "moves":moves, "retired": retired, "baselines": baselines, "server": server,
    }))
}
