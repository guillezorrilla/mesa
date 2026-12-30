//! The JSON types an operation's responses promise, compared without keeping any value.
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde_json::Value;

use super::expect::{json, media_type};
use super::snapshot::Snapshot;

const VISITS: usize = 1000;

/// Types by status, media type and place in the body. A place without a known type is absent.
#[derive(Default)]
pub(super) struct Shapes {
    types: BTreeMap<(String, String, String), BTreeSet<&'static str>>,
    visits: usize,
    /// A schema was too large or held a reference this review cannot follow.
    pub partial: bool,
}

// Every integer is a number, so narrowing to integer stays compatible.
fn named(name: &str) -> &'static [&'static str] {
    match name {
        "object" => &["object"],
        "array" => &["array"],
        "string" => &["string"],
        "boolean" => &["boolean"],
        "integer" => &["integer"],
        "number" => &["integer", "number"],
        "null" => &["null"],
        _ => &[],
    }
}

fn types(node: &Value) -> BTreeSet<&'static str> {
    let names = match &node["type"] {
        Value::String(name) => vec![name.as_str()],
        Value::Array(names) => names.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    };
    let mut types = names
        .into_iter()
        .flat_map(named)
        .copied()
        .collect::<BTreeSet<_>>();
    if !types.is_empty() && node["nullable"] == true {
        types.insert("null");
    }
    types
}

impl Shapes {
    pub fn add(&mut self, snapshot: &Snapshot, file: &str, status: &str, answer: &Value) {
        let Ok((file, answer, _)) = snapshot.resolve(file, answer) else {
            self.partial = true;
            return;
        };
        for (mime, media) in answer["content"].as_object().into_iter().flatten() {
            let mime = media_type(mime);
            if json(&mime) {
                if self.visits >= VISITS || mime.len() > 256 {
                    self.partial = true;
                    continue;
                }
                self.schema(snapshot, &file, &media["schema"], (status, &mime));
            }
        }
    }

    // Breadth first, so the limit drops the deepest fields. A choice of schemas is not compared.
    fn schema(&mut self, snapshot: &Snapshot, file: &str, schema: &Value, of: (&str, &str)) {
        let mut variant: BTreeMap<String, BTreeSet<&'static str>> = BTreeMap::new();
        let mut pending =
            VecDeque::from([(file.to_owned(), schema, String::new(), Vec::<&Value>::new())]);
        while let Some((file, node, at, mut above)) = pending.pop_front() {
            self.visits += 1;
            let Ok((file, node, _)) = snapshot.resolve(&file, node) else {
                self.partial = true;
                continue;
            };
            if node["writeOnly"] == true {
                continue;
            }
            let found = types(node);
            if !found.is_empty() {
                // allOf parts share a place, and a value there satisfies all of them.
                variant
                    .entry(at.clone())
                    .and_modify(|known| known.retain(|name| found.contains(name)))
                    .or_insert(found);
            }
            // A recursive schema repeats what its first occurrence already recorded.
            if above.iter().any(|seen| std::ptr::eq(*seen, node)) {
                continue;
            }
            above.push(node);
            let parts = node["allOf"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| (p, None, ""));
            let fields = node["properties"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, field)| (field, Some(key), ""));
            let containers = [("items", "[]"), ("additionalProperties", "{}")]
                .into_iter()
                .filter(|(key, _)| node[*key].is_object())
                .map(|(key, suffix)| (&node[key], None, suffix));
            for (child, key, suffix) in parts.chain(fields).chain(containers) {
                // Reserve the visit before cloning the ancestry or expanding the path.
                if self.visits + pending.len() >= VISITS {
                    self.partial = true;
                    break;
                }
                if key.is_some_and(|name| name.len() > 256) {
                    self.partial = true;
                    continue;
                }
                let place = match key {
                    Some(name) => format!("{at}{name:?}"),
                    None => format!("{at}{suffix}"),
                };
                if place.len() > 4096 {
                    self.partial = true;
                    continue;
                }
                pending.push_back((file.clone(), child, place, above.clone()));
            }
        }
        // Different content variants are alternatives, unlike allOf within one schema.
        for (place, allowed) in variant {
            self.types
                .entry((of.0.to_owned(), of.1.to_owned(), place))
                .or_default()
                .extend(allowed);
        }
    }

    /// Statuses that can now answer with a type the earlier contract ruled out.
    pub fn widened<'a>(&self, after: &'a Self) -> BTreeSet<&'a str> {
        after
            .types
            .iter()
            .filter(|(place, new)| {
                self.types
                    .get(*place)
                    .is_some_and(|old| !new.is_subset(old))
            })
            .map(|((status, _, _), _)| status.as_str())
            .collect()
    }
}
