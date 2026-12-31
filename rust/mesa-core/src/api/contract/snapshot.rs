//! A bounded graph of local documents at one commit or in the working tree.
use crate::api::checkout::{INVALID, LIMIT, read};
use crate::cli::output::Failure;
use crate::shared::{formats::yaml, hash::sha256};
use serde_json::Value;
use std::collections::BTreeMap;
const BAD_REF: &str =
    "A local reference is invalid or unresolved. Check its file and JSON pointer.";

pub(in crate::api) fn target<'a>(
    from: &str,
    reference: &'a str,
) -> Result<(String, &'a str), Failure> {
    let (file, pointer) = reference.split_once('#').unwrap_or((reference, ""));
    if file.len() > 4096 || pointer.len() > 4096 {
        return Err(Failure::usage(INVALID));
    }
    if file.is_empty() {
        return Ok((from.to_owned(), pointer));
    }
    if file.starts_with('/') || file.contains([':', '\\', '?', '%']) {
        return Err(Failure::usage(INVALID));
    }
    let mut parts: Vec<_> = from.split('/').collect();
    parts.pop();
    for part in file.split('/') {
        match part {
            "." => (),
            ".." => {
                parts.pop().ok_or_else(|| Failure::usage(INVALID))?;
            }
            _ => parts.push(part),
        }
    }
    let name = parts.join("/");
    if name.len() > 4096 {
        return Err(Failure::usage(INVALID));
    }
    let name = git_path::port::relative_file_path(name).map_err(|_| Failure::usage(INVALID))?;
    Ok((name, pointer))
}

fn references<'a>(
    node: &'a Value,
    responses: bool,
    refs: &mut Vec<&'a str>,
) -> Result<(), Failure> {
    match node {
        Value::Object(map) => {
            for (key, value) in map {
                if key == "$ref" {
                    refs.push(value.as_str().ok_or_else(|| Failure::usage(BAD_REF))?);
                } else if key == "operationRef"
                    && let Some(link) = value.as_str()
                {
                    // Only local Link Objects can point into a document we edit.
                    let file = link.split('#').next().unwrap_or_default();
                    if !file.contains(':') && !file.starts_with("//") {
                        refs.push(link);
                    }
                } else if !key.starts_with("x-")
                    && (key != "default" || responses)
                    && !matches!(key.as_str(), "example" | "examples" | "enum")
                {
                    references(value, key == "responses", refs)?;
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                references(item, false, refs)?;
            }
        }
        _ => (),
    }
    Ok(())
}

pub(super) struct Snapshot {
    pub files: BTreeMap<String, String>,
    documents: BTreeMap<String, Value>,
    pointers: Vec<(String, String)>,
}

impl Snapshot {
    pub fn load(root: &str, spec: &str, revision: Option<&str>) -> Result<Self, Failure> {
        let mut snapshot = Self {
            files: BTreeMap::new(),
            documents: BTreeMap::new(),
            pointers: Vec::new(),
        };
        let mut pending = vec![target("", spec)?.0];
        if pending[0] != spec || spec.is_empty() {
            return Err(Failure::usage(INVALID));
        }
        let mut total = 0;
        while let Some(path) = pending.pop() {
            if snapshot.files.contains_key(&path) {
                continue;
            }
            if !path.ends_with(".json") && !path.ends_with(".yaml") && !path.ends_with(".yml") {
                return Err(Failure::usage(INVALID));
            }
            if snapshot.files.len() >= 64 {
                return Err(Failure::usage("Review at most 64 specification files."));
            }
            let raw = read(root, &path, revision)?;
            total += raw.len();
            if total > LIMIT as usize {
                return Err(Failure::usage("Review up to 8 MiB per specification."));
            }
            let text = raw.trim_start_matches('\u{feff}');
            let doc: Value = if path.ends_with(".json") {
                serde_json::from_str(text).ok()
            } else {
                yaml::parse(text)
            }
            .ok_or_else(|| {
                Failure::usage("Cannot parse a specification file. Check the JSON or YAML syntax.")
            })?;
            let mut refs = Vec::new();
            references(&doc, false, &mut refs)?;
            if refs.len() + snapshot.pointers.len() > 4096 {
                return Err(Failure::usage("Review up to 4096 references."));
            }
            for reference in refs {
                let (name, pointer) = target(&path, reference)?;
                pending.push(name.clone());
                snapshot.pointers.push((name, pointer.to_owned()));
            }
            snapshot.files.insert(path.clone(), sha256(raw.as_bytes()));
            snapshot.documents.insert(path, doc);
        }
        for (file, pointer) in &snapshot.pointers {
            snapshot.documents[file]
                .pointer(pointer)
                .ok_or_else(|| Failure::usage(BAD_REF))?;
        }
        Ok(snapshot)
    }

    pub fn check_edit(&self, file: &str, updated: &Value) -> Result<(), Failure> {
        if self
            .pointers
            .iter()
            .any(|(name, pointer)| name == file && updated.pointer(pointer).is_none())
        {
            return Err(Failure::usage(
                "Another reference needs this method. Update that reference before renaming it.",
            ));
        }
        Ok(())
    }

    pub fn document(&self, spec: &str) -> &Value {
        &self.documents[spec]
    }

    pub fn resolve<'a>(
        &'a self,
        from: &str,
        mut node: &'a Value,
    ) -> Result<(String, &'a Value, Option<String>), Failure> {
        let mut location = None;
        let mut file = from.to_owned();
        for _ in 0..32 {
            let Some(reference) = node.get("$ref") else {
                return Ok((file, node, location));
            };
            if node.as_object().is_some_and(|map| {
                map.keys().any(|k| {
                    !matches!(k.as_str(), "$ref" | "description" | "summary")
                        && !k.starts_with("x-")
                })
            }) {
                return Err(Failure::usage(
                    "Move operation or schema fields beside a reference into its target before reviewing.",
                ));
            }
            let (name, pointer) = target(
                &file,
                reference.as_str().ok_or_else(|| Failure::usage(BAD_REF))?,
            )?;
            node = self
                .documents
                .get(&name)
                .and_then(|d| d.pointer(pointer))
                .ok_or_else(|| Failure::usage(BAD_REF))?;
            location = Some(pointer.to_owned());
            file = name;
        }
        Err(Failure::usage(
            "Check for circular or excessively deep operation references.",
        ))
    }
}
