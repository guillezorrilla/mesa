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
        Value::Null if node["properties"].is_object() => vec!["object"],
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
            if json(&media_type(mime)) {
                self.schema(snapshot, &file, &media["schema"], (status, mime));
            }
        }
    }

    // Breadth first, so the limit drops the deepest fields. A choice of schemas is not compared.
    fn schema(&mut self, snapshot: &Snapshot, file: &str, schema: &Value, of: (&str, &str)) {
        let mut pending =
            VecDeque::from([(file.to_owned(), schema, String::new(), Vec::<&Value>::new())]);
        while let Some((file, node, at, mut above)) = pending.pop_front() {
            if self.visits >= VISITS {
                self.partial = true;
                return;
            }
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
                self.types
                    .entry((of.0.to_owned(), of.1.to_owned(), at.clone()))
                    .and_modify(|known| known.retain(|name| found.contains(name)))
                    .or_insert_with(|| found.clone());
            }
            // A recursive schema repeats what its first occurrence already recorded.
            if above.iter().any(|seen| std::ptr::eq(*seen, node)) {
                continue;
            }
            above.push(node);
            for part in node["allOf"].as_array().into_iter().flatten() {
                pending.push_back((file.clone(), part, at.clone(), above.clone()));
            }
            for (name, field) in node["properties"].as_object().into_iter().flatten() {
                pending.push_back((file.clone(), field, format!("{at}{name:?}"), above.clone()));
            }
            for (key, place) in [("items", "[]"), ("additionalProperties", "{}")] {
                if node[key].is_object() {
                    pending.push_back((
                        file.clone(),
                        &node[key],
                        format!("{at}{place}"),
                        above.clone(),
                    ));
                }
            }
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
