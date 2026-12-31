//! Three-way acceptance of an upstream request, including unsaved edits in API Studio.
use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::{Auth, DraftBaseline, EncodedPair, Request};
use crate::cli::output::Failure;
use crate::shared::hash::sha256;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Update {
    mine: Request,
    incoming: Request,
    baseline: Option<DraftBaseline>,
    accepted: Option<String>,
}

fn digest(text: &str) -> String {
    sha256(text.as_bytes())
}

fn split(url: &str) -> (&str, &str, &str) {
    let (path, fragment) = url.split_at(url.find('#').unwrap_or(url.len()));
    let (base, query) = path.split_once('?').unwrap_or((path, ""));
    (base, query, fragment)
}

/// Suggest a move only for a unique pair in the same file with the same method and depth.
pub(super) fn moves<'a>(
    missing: impl Iterator<Item = (&'a str, &'a Request)>,
    added: impl Iterator<Item = (&'a str, &'a Request)>,
) -> BTreeMap<String, String> {
    let mut groups = BTreeMap::new();
    for ((file, row), side) in missing.map(|r| (r, 0)).chain(added.map(|r| (r, 1))) {
        let base = split(&row.url).0;
        let path = base.split_once("://").map_or(base, |(_, host)| {
            host.find('/').map_or("", |start| &host[start..])
        });
        let key = (file, &row.method, path.matches('/').count());
        groups
            .entry(key)
            .or_insert_with(|| [Vec::new(), Vec::new()])[side]
            .push(&row.id);
    }
    groups
        .into_values()
        .filter_map(|[old, new]| match (old.as_slice(), new.as_slice()) {
            ([from], [to]) => Some(((*from).clone(), (*to).clone())),
            _ => None,
        })
        .collect()
}

// The query editor retains original escaping, so compare decoded keys without rewriting the rows.
fn key(part: &str) -> String {
    let name = part.split_once('=').map_or(part, |(key, _)| key);
    digest(
        &url::form_urlencoded::parse(name.as_bytes())
            .next()
            .map(|(name, _)| name)
            .unwrap_or_default(),
    )
}

pub(super) fn baseline(row: &Request) -> DraftBaseline {
    let (base, query, _) = split(&row.url);
    DraftBaseline {
        body: digest(&row.body),
        headers: digest(&json!([row.headers, row.auth]).to_string()),
        checks: digest(&json!(row.checks).to_string()),
        base: digest(base),
        query: digest(query),
        keys: query
            .split('&')
            .filter(|s| !s.is_empty())
            .map(key)
            .collect(),
        name: digest(&row.name),
        folder: digest(&row.folder),
        method: digest(&row.method),
        description: digest(&row.description),
    }
}

fn route(row: &Request, next: &mut Request, old: Option<&DraftBaseline>) {
    let (base, query, fragment) = split(&row.url);
    let (new_base, new_query, new_fragment) = split(&next.url);
    let base = if old.is_some_and(|old| old.base == digest(new_base)) {
        base
    } else {
        new_base
    };
    let mut url = base.to_owned();
    if !row.params.is_empty() || old.is_none_or(|old| old.query != digest(query)) {
        // Enabled rows without descriptions live only in the URL. Keep local changes and
        // deletions, and append newly required keys unless already present (even disabled).
        let mut keys: BTreeSet<_> = query.split('&').map(key).collect();
        keys.extend(row.params.iter().map(|pair| key(&pair.part)));
        let mut merged = query.to_owned();
        next.params.clone_from(&row.params);
        for part in new_query.split('&').filter(|part| !part.is_empty()) {
            let name = key(part);
            if old.is_some_and(|old| old.keys.contains(&name)) || !keys.insert(name) {
                continue;
            }
            if !merged.is_empty() {
                merged.push('&');
            }
            merged.push_str(part);
            if !next.params.is_empty() {
                next.params.push(EncodedPair {
                    enabled: true,
                    part: part.to_owned(),
                    description: String::new(),
                });
            }
        }
        if !merged.is_empty() {
            url.push('?');
            url.push_str(&merged);
        }
    } else if !new_query.is_empty() {
        url.push('?');
        url.push_str(new_query);
    }
    url.push_str(if fragment.is_empty() {
        new_fragment
    } else {
        fragment
    });
    next.url = url;
}

pub(super) fn resolve(input: &Value) -> Result<Value, Failure> {
    let Update {
        mine,
        mut incoming,
        baseline: previous,
        accepted,
    } = Update::deserialize(input)
        .map_err(|_| Failure::usage("Expected a backend draft update."))?;
    if mine.id != incoming.id {
        return Err(Failure::usage("The update belongs to a different request."));
    }
    // Older libraries only retained the whole-request fingerprint.
    let previous = previous.or_else(|| {
        accepted
            .filter(|v| v == &digest(&json!(mine).to_string()))
            .map(|_| baseline(&mine))
    });
    let old = previous.as_ref();
    route(&mine, &mut incoming, old);
    let local = baseline(&mine);
    incoming.settings = mine.settings;
    // Checkout generation does not own local client choices or imported execution guards.
    incoming.client = mine.client;
    incoming.examples = mine.examples;
    incoming.postman_id = mine.postman_id;
    incoming.requires_script |= mine.requires_script;
    if !mine.runner_hooks.empty() {
        incoming.runner_hooks = mine.runner_hooks;
    }
    if mine.body_draft.is_some() || old.is_none_or(|old| old.body != local.body) {
        incoming.body = mine.body;
        incoming.body_draft = mine.body_draft;
    }
    if old.is_none_or(|old| old.checks != local.checks) {
        incoming.checks = mine.checks;
    }
    if old.is_none_or(|old| old.headers != local.headers) {
        incoming.headers = mine.headers;
        if !matches!(incoming.auth, Some(Auth::Blocked)) {
            incoming.auth = mine.auth;
        }
    }
    if let Some(old) = old {
        if old.name == digest(&incoming.name) {
            incoming.name = mine.name;
        }
        if old.description == digest(&incoming.description) {
            incoming.description = mine.description;
        }
        if old.folder == digest(&incoming.folder) {
            incoming.folder = mine.folder;
        }
        if old.method == digest(&incoming.method) {
            incoming.method = mine.method;
        }
    }
    Ok(json!(incoming))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Settings;

    #[test]
    fn backend_sync_accepts_generated_fields_after_restart_and_keeps_local_query() {
        let original: Request = serde_json::from_value(json!({
            "id":"boats","name":"Boats","method":"GET","folder":"","description":"",
            "url":"https://old.invalid/boats?limit={{limit}}&skip={{skip}}",
            "headers":[],"body":"old example","settings":Settings::default(),
            "checks":[{"kind":"status","value":200}]
        }))
        .unwrap();
        let saved = serde_json::to_string(&baseline(&original)).unwrap();
        assert!(!saved.contains("old example"));
        let mut mine = original.clone();
        mine.url = "https://old.invalid/boats?limit=two%20words".into();
        let mut incoming = json!(original);
        incoming["url"] =
            json!("https://new.invalid/boats?limit={{limit}}&skip={{skip}}&port={{port}}");
        incoming["headers"] = json!([{"key":"Authorization","value":"Bearer {{token}}","description":"","enabled":true}]);
        incoming["body"] = json!("new example");
        incoming["checks"] = json!([{"kind":"status","value":201}]);
        let update = json!({"mine":mine, "incoming":incoming, "baseline":serde_json::from_str::<Value>(&saved).unwrap()});
        let merged = resolve(&update).expect("valid update");
        assert_eq!(
            merged["url"],
            "https://new.invalid/boats?limit=two%20words&port={{port}}"
        );
        assert_eq!(merged["headers"], incoming["headers"]);
        assert_eq!(merged["checks"], incoming["checks"]);
        assert_eq!(merged["body"], incoming["body"]);

        let mut edited = update;
        edited["mine"]["body"] = json!("my example");
        edited["mine"]["checks"] = json!([{"kind":"status","value":202}]);
        edited["mine"]["params"] = json!([
            {"part":"limit=two%20words","description":"local","enabled":true},
            {"part":"port=local","description":"","enabled":false}
        ]);
        let merged = resolve(&edited).expect("valid local changes");
        assert_eq!(merged["body"], "my example");
        assert_eq!(merged["checks"], edited["mine"]["checks"]);
        assert_eq!(merged["params"], edited["mine"]["params"]);
        assert_eq!(merged["url"], "https://new.invalid/boats?limit=two%20words");
    }
}
