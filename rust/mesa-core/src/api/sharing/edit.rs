//! Compare one saved request with a handoff template, then take only the accepted fields.
use std::collections::HashSet;

use serde::Serialize;

use super::definitions::{
    body_template, header_template, needs_auth, query_credentials, reference, route,
};
use crate::api::{Auth, Pair, Request, model::token, store::credential_header};

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Field {
    Method,
    Path,
    Query,
    Headers,
    RemovedHeaders,
    Body,
    Authorization,
    Capture,
}

/// The URL as a handoff with literal paths would carry it: no host, query value or fragment.
pub(super) fn template(request: &Request) -> String {
    let filters = request.params.iter().filter(|p| p.enabled).count();
    route(&request.url, true, filters)
}

pub(super) fn summary(request: &Request) -> String {
    format!("{} {}", request.method, template(request))
}

// A literal is named, never shown.
fn header_line(header: &Pair) -> String {
    match header_template(&header.value) {
        "" => format!("{} (value not shown)", header.key),
        reference => format!("{}: {reference}", header.key),
    }
}

fn body_line(request: &Request) -> String {
    match body_template(request) {
        "" => "No body".into(),
        reference => format!("Body {reference}"),
    }
}

fn capture_line(request: &Request) -> String {
    request
        .runner_hooks
        .output
        .as_ref()
        .map_or("No capture".into(), |b| {
            format!("Captures {} as {}", b.source, b.name)
        })
}

/// What the saved request and the handoff hold in each changed field, one per line.
pub(super) fn sides(saved: &Request, shared: &Request, fields: &[Field]) -> (String, String) {
    let (mut ours, mut theirs) = (vec![summary(saved)], vec![summary(shared)]);
    for field in fields {
        match field {
            // The summary already shows these.
            Field::Method | Field::Path | Field::Query => {}
            Field::Headers => {
                let headers = compare_headers(saved, shared);
                ours.extend(
                    headers
                        .replaced
                        .iter()
                        .map(|&i| header_line(&saved.headers[i])),
                );
                theirs.extend(headers.added.into_iter().map(header_line));
            }
            Field::RemovedHeaders => {
                let headers = compare_headers(saved, shared);
                ours.extend(
                    headers
                        .removed
                        .iter()
                        .map(|&i| header_line(&saved.headers[i])),
                );
                theirs.push("Headers not in the handoff".into());
            }
            Field::Body => {
                ours.push(body_line(saved));
                theirs.push(body_line(shared));
            }
            Field::Authorization => theirs.push("Needs authorization".into()),
            Field::Capture => {
                ours.push(capture_line(saved));
                theirs.push(capture_line(shared));
            }
        }
    }
    (ours.join("\n"), theirs.join("\n"))
}

fn origin_start(path: &str) -> usize {
    path.find("://")
        .map_or(if path.starts_with("//") { 2 } else { 0 }, |i| i + 3)
}

fn segments(url: &str) -> Vec<&str> {
    let path = url.trim().split(['?', '#']).next().unwrap_or_default();
    path[origin_start(path)..].split('/').collect()
}

/// A local literal can template to the same mask as the base. Compare it only here, never in the preview.
pub(super) fn hidden_path(saved: &Request, prior: &Request, shared: &Request) -> bool {
    let (old, new) = (template(prior), template(shared));
    let (ours, old, new) = (segments(&saved.url), segments(&old), segments(&new));
    old.iter().enumerate().skip(1).any(|(i, part)| {
        *part == format!("{{{{path{i}}}}}")
            && ours.get(i) != Some(part)
            && new.get(i) != Some(part)
            && ours.get(i) != new.get(i)
    })
}

// Hosts are personal. A mask in the handoff can stand for any literal segment here.
fn same_segment(index: usize, saved: &str, shared: &str) -> bool {
    index == 0 || saved == shared || (shared == format!("{{{{path{index}}}}}") && !reference(saved))
}

fn same_path(saved: &str, shared: &str) -> bool {
    saved.split('/').count() == shared.split('/').count()
        && saved
            .split('/')
            .zip(shared.split('/'))
            .enumerate()
            .all(|(i, (a, b))| same_segment(i, a, b))
}

fn credential(header: &Pair) -> bool {
    credential_header(&header.key, &header.description)
}

// Credentials stay personal, so a credential header matches on its name alone.
fn same_header(saved: &Pair, shared: &Pair) -> bool {
    saved.key.eq_ignore_ascii_case(&shared.key)
        && (credential(saved) || header_template(&saved.value) == header_template(&shared.value))
}

/// Saved rows by index, and the handoff rows no saved row matches.
struct Headers<'a> {
    replaced: Vec<usize>,
    removed: Vec<usize>,
    added: Vec<&'a Pair>,
}

impl Headers<'_> {
    fn names(&self, saved: &Request, fields: &[Field]) -> HashSet<String> {
        let mut names = HashSet::new();
        let mut keep = |rows: &[usize]| {
            names.extend(
                rows.iter()
                    .map(|&i| saved.headers[i].key.to_ascii_lowercase()),
            );
        };
        if fields.contains(&Field::RemovedHeaders) {
            keep(&self.removed);
        }
        if fields.contains(&Field::Headers) {
            keep(&self.replaced);
            names.extend(self.added.iter().map(|h| h.key.to_ascii_lowercase()));
        }
        names
    }
}

/// Matches each occurrence once, as a name can repeat. A handoff leaves disabled and invalid
/// headers out, so a row it lacks is replaced only when an unmatched row takes its name.
fn compare_headers<'a>(saved: &Request, shared: &'a Request) -> Headers<'a> {
    let authorized = needs_auth(saved);
    let mut added: Vec<&Pair> = shared
        .headers
        .iter()
        .filter(|h| !(authorized && credential(h)))
        .collect();
    let mut lost = vec![];
    // Enabled rows match first, so a disabled copy never makes one look lost.
    for enabled in [true, false] {
        for (i, header) in saved.headers.iter().enumerate() {
            if header.enabled != enabled {
                continue;
            }
            if credential(header) {
                added.retain(|h| !same_header(header, h));
            } else if let Some(found) = added.iter().position(|h| same_header(header, h)) {
                added.remove(found);
            } else if enabled && token(&header.key) {
                lost.push(i);
            }
        }
    }
    let mut spare = added.clone();
    let (replaced, removed) = lost.into_iter().partition(|&i| {
        let key = &saved.headers[i].key;
        let found = spare.iter().position(|h| h.key.eq_ignore_ascii_case(key));
        found.map(|at| spare.remove(at)).is_some()
    });
    Headers {
        replaced,
        removed,
        added,
    }
}

/// One side can edit a header the other removed, or both can add it. Compare those by name.
pub(super) fn header_conflict(
    saved: &Request,
    prior: &Request,
    shared: &Request,
    field: Field,
) -> bool {
    const BOTH: &[Field] = &[Field::Headers, Field::RemovedHeaders];
    let here = compare_headers(saved, prior).names(saved, BOTH);
    let upstream = compare_headers(prior, shared).names(prior, BOTH);
    compare_headers(saved, shared)
        .names(saved, &[field])
        .iter()
        .any(|name| here.contains(name) && upstream.contains(name))
}

fn without(headers: &mut Vec<Pair>, rows: &[usize]) {
    let mut index = 0..;
    headers.retain(|_| !index.next().is_some_and(|i| rows.contains(&i)));
}

/// Fields of `saved` that a handoff changes. Masked values never count as a difference.
pub(super) fn diff(saved: &Request, shared: &Request) -> Vec<Field> {
    let headers = compare_headers(saved, shared);
    let (ours, theirs) = (template(saved), template(shared));
    let (path, query) = ours.split_once('?').unwrap_or((ours.as_str(), ""));
    let (new_path, new_query) = theirs.split_once('?').unwrap_or((theirs.as_str(), ""));
    [
        (Field::Method, saved.method != shared.method),
        (Field::Path, !same_path(path, new_path)),
        // A masked filter count cannot identify which pair holds a local credential.
        (
            Field::Query,
            query != new_query && !query_credentials(saved),
        ),
        (
            Field::Headers,
            !headers.added.is_empty() || !headers.replaced.is_empty(),
        ),
        (Field::RemovedHeaders, !headers.removed.is_empty()),
        (Field::Body, body_template(saved) != body_template(shared)),
        (
            Field::Authorization,
            shared.auth.is_some() && !needs_auth(saved),
        ),
        (
            Field::Capture,
            saved.runner_hooks.output != shared.runner_hooks.output,
        ),
    ]
    .into_iter()
    .filter_map(|(field, changed)| changed.then_some(field))
    .collect()
}

// Keep the literal host, and each literal segment that still lines up with the shared path.
fn retarget(path: &str, shared: &str) -> String {
    let own = route(path, true, 0);
    let own: Vec<&str> = own.split('/').collect();
    let new: Vec<&str> = shared.split('/').collect();
    let start = origin_start(path);
    let mut raw: Vec<&str> = path[start..].split('/').collect();
    if raw.len() != own.len() || raw[0].is_empty() {
        return path.to_owned();
    }
    raw[0] = &path[..start + raw[0].len()];
    let aligned = own.len() == new.len();
    new.iter()
        .enumerate()
        .map(|(i, segment)| {
            if (i == 0 || aligned) && same_segment(i, own[i], segment) {
                raw[i]
            } else {
                *segment
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub(super) fn apply(saved: &mut Request, shared: &Request, fields: &[Field]) {
    let raw = saved.url.trim().to_owned();
    let (path, tail) = raw.split_at(raw.find(['?', '#']).unwrap_or(raw.len()));
    let theirs = template(shared);
    let (new_path, new_tail) = theirs.split_at(theirs.find('?').unwrap_or(theirs.len()));
    for field in fields {
        match field {
            Field::Method => saved.method.clone_from(&shared.method),
            // Both parts of the URL are written together below.
            Field::Path | Field::Query => {}
            Field::Headers => {
                let headers = compare_headers(saved, shared);
                without(&mut saved.headers, &headers.replaced);
                saved
                    .headers
                    .extend(headers.added.into_iter().map(|h| Pair {
                        enabled: false,
                        ..h.clone()
                    }));
            }
            Field::RemovedHeaders => {
                let headers = compare_headers(saved, shared);
                without(&mut saved.headers, &headers.removed);
            }
            Field::Body => {
                saved.body.clone_from(&shared.body);
                saved.body_draft = None;
            }
            Field::Authorization => saved.auth = Some(Auth::Blocked),
            Field::Capture => saved
                .runner_hooks
                .output
                .clone_from(&shared.runner_hooks.output),
        }
    }
    let query = fields.contains(&Field::Query);
    if query || fields.contains(&Field::Path) {
        let path = if fields.contains(&Field::Path) {
            retarget(path, new_path)
        } else {
            path.to_owned()
        };
        saved.url = path + if query { new_tail } else { tail };
    }
    if query {
        saved.params.retain(|p| !p.enabled);
    }
}
