//! Review two copies of a collection by name. Only changes accepted by ID reach the result.
use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::definitions::{shared_name, variable};
use super::edit::{self, Field};
use crate::api::{Collection, Pair, Request, draft};
use crate::cli::output::Failure;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    local: Collection,
    incoming: Collection,
    /// The handoff both copies started from, when its revision is known.
    #[serde(default)]
    base: Option<Vec<Collection>>,
    #[serde(default)]
    accept: HashSet<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Added,
    Edited,
    Removed,
    Ambiguous,
    Unsupported,
}

/// Where the change was made. Unknown without a base.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Side {
    Incoming,
    Local,
    Both,
}

#[derive(Serialize)]
struct Change {
    id: String,
    subject: &'static str,
    kind: Kind,
    name: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    fields: Vec<Field>,
    #[serde(skip_serializing_if = "Option::is_none")]
    side: Option<Side>,
    acceptable: bool,
    accepted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    local: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    incoming: Option<String>,
}

fn new_change(id: &str, name: &str, kind: Kind) -> Change {
    Change {
        id: id.into(),
        subject: "request",
        kind,
        name: name.trim().into(),
        fields: vec![],
        side: None,
        acceptable: true,
        accepted: false,
        local: None,
        incoming: None,
    }
}

fn by_name(requests: &[Request]) -> HashMap<&str, Option<&Request>> {
    let mut index = HashMap::new();
    for request in requests {
        index
            .entry(request.name.trim())
            .and_modify(|r| *r = None)
            .or_insert(Some(request));
    }
    index
}

// The other checkout sees a generated label with or without its literal path.
fn shared_names(request: &Request) -> HashSet<String> {
    [false, true]
        .map(|paths| shared_name(request, paths).trim().to_owned())
        .into()
}

// A handoff cannot describe these, so it cannot edit or remove them either.
fn guarded(request: &Request) -> bool {
    let mut hooks = request.runner_hooks.clone();
    hooks.output = None;
    request.client.is_some() || request.requires_script || !hooks.empty()
}

// A base header was enabled when it was exported. Restoring disabled it.
fn starting_point(mut base: Vec<Collection>, name: &str) -> Result<Collection, Failure> {
    base.retain(|c| c.name.trim() == name.trim());
    let mut found = base.pop().filter(|_| base.is_empty()).ok_or_else(|| Failure::new(
        "conflict",
        "The starting revision needs exactly one collection with this name. Choose another revision or clear it to compare without a base.",
    ))?;
    for header in found.requests.iter_mut().flat_map(|r| &mut r.headers) {
        header.enabled = true;
    }
    Ok(found)
}

fn variable_id(key: &str) -> String {
    format!("variable:{}", key.trim())
}

fn keys(collection: &Collection) -> BTreeSet<&str> {
    collection.variables.iter().map(|v| v.key.trim()).collect()
}

fn variable_changes(
    local: &Collection,
    incoming: &Collection,
    base: Option<&Collection>,
    accept: &HashSet<String>,
) -> Vec<Change> {
    let (ours, prior) = (keys(local), base.map(keys));
    ours.symmetric_difference(&keys(incoming))
        .filter(|key| variable(key))
        .map(|key| {
            let known = prior.as_ref().map(|keys| keys.contains(key));
            let here = ours.contains(key);
            let kind = if here { Kind::Removed } else { Kind::Added };
            let mut change = new_change(&variable_id(key), key, kind);
            change.subject = "variable";
            // Absent from the base means the side that has it added it.
            change.side = known.map(|known| {
                if known == here {
                    Side::Incoming
                } else {
                    Side::Local
                }
            });
            change.acceptable = change.side != Some(Side::Local);
            change.accepted = change.acceptable && accept.contains(&change.id);
            change
        })
        .collect()
}

/// Says where an edit was made, and keeps only the fields the handoff changed.
fn place(change: &mut Change, old: Option<Option<&Request>>, ours: &Request, theirs: &Request) {
    let Some(prior) = old else { return };
    let Some(prior) = prior else {
        change.side = Some(Side::Both);
        return;
    };
    let upstream = edit::diff(prior, theirs);
    let here = edit::diff(ours, prior);
    if !change.fields.iter().any(|f| upstream.contains(f)) {
        change.side = Some(Side::Local);
        change.acceptable = false;
        return;
    }
    // Fields edited only here stay out of the change.
    change.fields.retain(|f| upstream.contains(f));
    let conflict = change
        .fields
        .iter()
        .any(|f| here.contains(f) || edit::header_conflict(ours, prior, theirs, *f))
        || (change.fields.contains(&Field::Path) && edit::hidden_path(ours, prior, theirs));
    change.side = Some(if conflict { Side::Both } else { Side::Incoming });
}

pub(super) fn run(input: Input) -> Result<(Value, String), Failure> {
    let Input {
        mut local,
        incoming,
        base,
        accept,
    } = input;
    if draft::owns_id(&local.id) {
        return Err(Failure::usage(
            "Copy this handoff. A backend draft keeps its checkout link.",
        ));
    }
    let base = base
        .map(|items| starting_point(items, &incoming.name))
        .transpose()?;
    let before = base.as_ref().map(|c| by_name(&c.requests));
    let mut owners: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, request) in local.requests.iter().enumerate() {
        for name in shared_names(request) {
            owners.entry(name).or_default().push(i);
        }
    }
    let names = by_name(&incoming.requests);
    let mut claimed: HashSet<usize> = HashSet::new();
    let mut changes = vec![];
    let mut edits = vec![];
    let mut added = vec![];
    for theirs in &incoming.requests {
        let name = theirs.name.trim();
        let old = before
            .as_ref()
            .map(|index| index.get(name).copied().flatten());
        let found = owners.get(name).map(Vec::as_slice).unwrap_or_default();
        let single = match found {
            [i] if names[name].is_some() && !claimed.contains(i) => Some(*i),
            _ => None,
        };
        let mut change = new_change(&format!("incoming:{}", theirs.id), name, Kind::Added);
        change.incoming = Some(edit::summary(theirs));
        if let Some(i) = single {
            claimed.insert(i);
            let ours = &local.requests[i];
            change.local = Some(edit::summary(ours));
            if guarded(ours) {
                change.kind = Kind::Unsupported;
                change.acceptable = false;
                changes.push(change);
                continue;
            }
            // Absent headers are reviewed apart, so accepting an edit never removes one.
            let (gone, edited): (Vec<Field>, Vec<Field>) = edit::diff(ours, theirs)
                .into_iter()
                .partition(|f| *f == Field::RemovedHeaders);
            let mut headers = new_change(&format!("headers:{}", theirs.id), name, Kind::Removed);
            headers.subject = "headers";
            change.kind = Kind::Edited;
            for (mut change, fields) in [(change, edited), (headers, gone)] {
                if fields.is_empty() {
                    continue;
                }
                change.fields = fields;
                place(&mut change, old, ours, theirs);
                let (here, there) = edit::sides(ours, theirs, &change.fields);
                change.local = Some(here);
                change.incoming = Some(there);
                if change.acceptable && accept.contains(&change.id) {
                    change.accepted = true;
                    edits.push((i, theirs, change.fields.clone()));
                }
                changes.push(change);
            }
            continue;
        } else {
            if found.is_empty() {
                change.side = old.map(|prior| match prior {
                    None => Side::Incoming,
                    Some(prior) if edit::diff(prior, theirs).is_empty() => Side::Local,
                    Some(_) => Side::Both,
                });
            } else {
                claimed.extend(found.iter().copied());
            }
            if !found.is_empty() || names[name].is_none() {
                change.kind = Kind::Ambiguous;
            }
            change.acceptable = change.side != Some(Side::Local);
            if change.acceptable && accept.contains(&change.id) {
                change.accepted = true;
                added.push(theirs.clone());
            }
        }
        changes.push(change);
    }
    let mut removals = HashSet::new();
    for (i, ours) in local.requests.iter().enumerate() {
        if claimed.contains(&i) || guarded(ours) {
            continue;
        }
        let mut change = new_change(&format!("remove:{}", ours.id), &ours.name, Kind::Removed);
        change.local = Some(edit::summary(ours));
        change.side = before.as_ref().map(|index| {
            let prior = shared_names(ours)
                .iter()
                .find_map(|name| index.get(name.as_str()).copied().flatten());
            match prior {
                None => Side::Local,
                Some(prior) if edit::diff(ours, prior).is_empty() => Side::Incoming,
                Some(_) => Side::Both,
            }
        });
        change.acceptable = change.side != Some(Side::Local);
        change.accepted = change.acceptable && accept.contains(&change.id);
        if change.accepted {
            removals.insert(ours.id.clone());
        }
        changes.push(change);
    }
    changes.extend(variable_changes(&local, &incoming, base.as_ref(), &accept));
    let accepted: HashSet<&str> = changes
        .iter()
        .filter(|c| c.accepted)
        .map(|c| c.id.as_str())
        .collect();
    if accept.iter().any(|id| !accepted.contains(id.as_str())) {
        return Err(Failure::new(
            "conflict",
            "An accepted change is no longer available. Review the handoff again.",
        ));
    }
    for (i, theirs, fields) in edits {
        edit::apply(&mut local.requests[i], theirs, &fields);
    }
    local.requests.retain(|r| !removals.contains(&r.id));
    local.requests.extend(added);
    // An ID names a key only one side has, so each accepted key is either dropped or added.
    let selected = |v: &Pair| accepted.contains(variable_id(&v.key).as_str());
    local.variables.retain(|v| !selected(v));
    local
        .variables
        .extend(incoming.variables.into_iter().filter(selected));
    let text = format!(
        "{} changes, {} accepted. Nothing saved.",
        changes.len(),
        accepted.len()
    );
    Ok((json!({"changes": changes, "collection": local}), text))
}
