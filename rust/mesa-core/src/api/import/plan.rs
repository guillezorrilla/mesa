//! A detached plan over names and identities. Neither side needs to disclose variable values.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    workspace: Inventory,
    incoming: Inventory,
    #[serde(default)]
    all: Action,
    #[serde(default)]
    choices: HashMap<String, Action>,
}

#[derive(Deserialize)]
struct Inventory {
    collections: Vec<Item>,
    environments: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    id: String,
    postman_id: Option<String>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    folder: String,
}

#[derive(Deserialize)]
struct Item {
    #[serde(flatten)]
    key: Identity,
    #[serde(default)]
    variables: Vec<Variable>,
    #[serde(default)]
    requests: Vec<Identity>,
}

#[derive(Deserialize)]
struct Variable {
    key: String,
}

// Return references into the source preview only. No value or local edit crosses this boundary.
#[derive(Serialize)]
pub(crate) struct Additions {
    requests: Vec<String>,
    variables: Vec<usize>,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Action {
    #[default]
    Copy,
    Replace,
    Merge,
    Skip,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Row {
    id: String,
    action: Action,
    name: String,
    match_kind: &'static str,
    target_id: Option<String>,
    request_ids: HashMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    additions: Option<Additions>,
}

impl Input {
    pub(crate) fn plan(&self) -> Result<Vec<Row>, String> {
        let mut ids = HashSet::new();
        let mut rows = vec![];
        for (local, incoming) in [
            (&self.workspace.collections, &self.incoming.collections),
            (&self.workspace.environments, &self.incoming.environments),
        ] {
            for item in local.iter().chain(incoming) {
                for key in std::iter::once(&item.key).chain(&item.requests) {
                    if key.id.trim().is_empty()
                        || !ids.insert(&key.id)
                        || key.postman_id.as_ref().is_some_and(|s| s.trim().is_empty())
                    {
                        return Err(
                            "Preview again with unique local IDs and nonempty source IDs.".into(),
                        );
                    }
                }
            }
            self.group(local, incoming, &mut rows)?;
        }
        if self
            .choices
            .keys()
            .any(|id| !rows.iter().any(|r| &r.id == id))
        {
            return Err("An import choice does not belong to this preview.".into());
        }
        Ok(rows)
    }

    fn group(&self, local: &[Item], incoming: &[Item], rows: &mut Vec<Row>) -> Result<(), String> {
        let mut reserved: HashSet<_> = local
            .iter()
            .chain(incoming)
            .map(|i| i.name().to_owned())
            .collect();
        let names = unique(local.iter().map(|i| (i.name(), i)));
        let sources = unique(
            local
                .iter()
                .filter_map(|i| Some((i.key.postman_id.as_deref()?, i))),
        );
        let lookup = |item: &Item| {
            let source = item
                .key
                .postman_id
                .as_deref()
                .and_then(|id| sources.get(id));
            (
                source.is_some(),
                source.or_else(|| names.get(item.name())).copied(),
            )
        };
        // A pair of incoming files claiming one target is ambiguous in either order.
        let claims = unique(incoming.iter().filter_map(|item| {
            let old = lookup(item).1.flatten()?;
            Some((old.key.id.as_str(), ()))
        }));
        let mut seen: HashSet<_> = local.iter().map(Item::name).collect();
        for item in incoming {
            let base = item.name();
            let duplicate = seen.contains(base);
            let (matches_id, found) = lookup(item);
            let target = found
                .flatten()
                .filter(|old| claims[old.key.id.as_str()].is_some());
            let backend = target.is_some_and(|old| crate::api::draft::owns_id(&old.key.id));
            let target = target.filter(|_| !backend);
            let kind = if backend {
                "backend"
            } else if found.is_some() && target.is_none() {
                "ambiguous"
            } else if matches_id {
                "postmanId"
            } else if found.is_some() {
                "name"
            } else if duplicate {
                "batch"
            } else {
                "new"
            };
            let action = self
                .choices
                .get(&item.key.id)
                .copied()
                .unwrap_or(match self.all {
                    Action::Replace | Action::Merge if target.is_none() => {
                        if matches!(kind, "ambiguous" | "backend") {
                            Action::Skip
                        } else {
                            Action::Copy
                        }
                    }
                    other => other,
                });
            let mut name = base.to_owned();
            let request_ids = target
                .map(|old| retained_ids(&old.requests, &item.requests))
                .unwrap_or_default();
            let mut additions = None;
            if let Action::Merge = action {
                let old = target.ok_or("Merge needs one unambiguous destination.")?;
                name = old.name().to_owned();
                additions = Some(item.additions(old));
            } else if let Action::Replace = action {
                let old = target.ok_or("Replace needs one unambiguous destination.")?;
                // A renamed source cannot take another definition's name.
                if duplicate && old.name() != base {
                    name = old.name().to_owned();
                }
                seen.insert(base);
            } else if let Action::Copy = action
                && !seen.insert(base)
            {
                let mut suffix = 2;
                while !reserved.insert(name.clone()) {
                    name = format!("{base} ({suffix})");
                    suffix += 1;
                }
            }
            rows.push(Row {
                id: item.key.id.clone(),
                name,
                action,
                match_kind: kind,
                target_id: target.map(|old| old.key.id.clone()),
                request_ids,
                additions,
            });
        }
        Ok(())
    }
}

impl Item {
    // Exclude all duplicates, including collisions inside the batch. A renamed source still
    // belongs to its previous owner. An unrelated source cannot claim an existing display name.
    fn additions(&self, old: &Item) -> Additions {
        let requests = || old.requests.iter().chain(&self.requests);
        let names = unique(requests().map(|r| ((r.folder.trim(), r.name.trim()), ())));
        let ids = unique(requests().filter_map(|r| Some((r.postman_id.as_deref()?, ()))));
        let keys = unique(
            old.variables
                .iter()
                .chain(&self.variables)
                .map(|v| (v.key.trim(), ())),
        );
        Additions {
            requests: self
                .requests
                .iter()
                .filter(|r| {
                    let name = r.name.trim();
                    !name.is_empty()
                        && names[&(r.folder.trim(), name)].is_some()
                        && r.postman_id.as_deref().is_none_or(|id| ids[id].is_some())
                })
                .map(|r| r.id.clone())
                .collect(),
            variables: self
                .variables
                .iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    let key = v.key.trim();
                    (!key.is_empty() && keys[key].is_some()).then_some(i)
                })
                .collect(),
        }
    }

    fn name(&self) -> &str {
        let name = self.key.name.trim();
        if name.is_empty() { "Untitled" } else { name }
    }
}

fn unique<K: Eq + std::hash::Hash, T>(
    entries: impl Iterator<Item = (K, T)>,
) -> HashMap<K, Option<T>> {
    let mut index = HashMap::new();
    for (key, value) in entries {
        index
            .entry(key)
            .and_modify(|v| *v = None)
            .or_insert(Some(value));
    }
    index
}

fn retained_ids(old: &[Identity], incoming: &[Identity]) -> HashMap<String, String> {
    fn by_source(list: &[Identity]) -> HashMap<&str, Option<&str>> {
        unique(
            list.iter()
                .filter_map(|item| Some((item.postman_id.as_deref()?, item.id.as_str()))),
        )
    }
    let previous = by_source(old);
    by_source(incoming)
        .into_iter()
        .filter_map(|(source, new)| {
            Some((
                new?.to_owned(),
                previous.get(source).copied().flatten()?.to_owned(),
            ))
        })
        .collect()
}
