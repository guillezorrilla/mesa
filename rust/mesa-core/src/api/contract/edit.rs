//! Patch one method token in its owning document without serializing unrelated fields.
use super::{drift::Routes, snapshot::Snapshot};
use crate::api::{checkout, model::openapi_method};
use crate::cli::output::Failure;
use crate::projects::files;
use crate::shared::{formats::yaml as format, hash::sha256};
use serde_json::{Value, json};
use yaml::{Kind, Node, Pair, YamlValue};

fn unsupported() -> Failure {
    Failure::usage(
        "Choose an unshared operation with a plain or quoted method key and an unused HTTP method.",
    )
}

fn pair<'a>(node: &'a Node, key: &str) -> Option<&'a Pair> {
    let Kind::Map(entries) = &node.kind else {
        return None;
    };
    let name = YamlValue::Str(key.encode_utf16().collect());
    entries
        .iter()
        .find(|entry| matches!(&entry.key.kind, Kind::Scalar(s) if s.value == name))
}

fn method_range(text: &str, pointer: &str, method: &str) -> Option<[usize; 3]> {
    let doc = yaml::parse_document(text);
    if !doc.errors.is_empty() {
        return None;
    }
    let mut node = doc.contents.as_ref()?;
    for part in pointer.split('/').skip(1) {
        node = pair(node, &part.replace("~1", "/").replace("~0", "~"))?
            .value
            .as_ref()?;
    }
    pair(node, method)?.key.range
}

pub(super) fn change(
    root: &str,
    snapshot: &Snapshot,
    routes: &Routes,
    label: &str,
    to: &str,
) -> Result<String, Failure> {
    let op = routes.get(label).ok_or_else(unsupported)?;
    let (method, path) = label.split_once(' ').ok_or_else(unsupported)?;
    let prefix = format!("{method} ");
    let method = method.to_ascii_lowercase();
    let to = to.to_ascii_lowercase();
    if !openapi_method(&to)
        || routes.contains_key(&format!("{} {path}", to.to_ascii_uppercase()))
        || routes.iter().any(|(other, row)| {
            other != label && other.starts_with(&prefix) && row.origin == op.origin
        })
    {
        return Err(unsupported());
    }
    let (file, pointer) = &op.origin;
    let mut expected = snapshot.document(file).clone();
    let item = expected
        .pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .ok_or_else(unsupported)?;
    let operation = item.remove(&method).ok_or_else(unsupported)?;
    if item.insert(to.clone(), operation).is_some() {
        return Err(unsupported());
    }
    snapshot.check_edit(file, &expected)?;
    let raw = checkout::read(root, file, None)?;
    if sha256(raw.as_bytes()) != snapshot.files[file] {
        return Err(Failure::new(
            "conflict",
            "The source changed. Review again.",
        ));
    }
    let text = raw.trim_start_matches('\u{feff}');
    let [start, end, _] = method_range(text, pointer, &method).ok_or_else(unsupported)?;
    let mut units: Vec<_> = text.encode_utf16().collect();
    let token = String::from_utf16(units.get(start..end).ok_or_else(unsupported)?)
        .map_err(|_| unsupported())?;
    if token != method && token != format!("'{method}'") && token != format!("\"{method}\"") {
        return Err(unsupported());
    }
    units.splice(start..end, token.replace(&method, &to).encode_utf16());
    let updated = String::from_utf16(&units).map_err(|_| unsupported())?;
    let parsed = if file.ends_with(".json") {
        serde_json::from_str(&updated).ok()
    } else {
        format::parse(&updated)
    };
    if parsed.as_ref() != Some(&expected) {
        return Err(unsupported());
    }
    files::change(
        "write",
        json!({"path":root}),
        file,
        "",
        &updated,
        Some(&snapshot.files[file]),
    )
    .map_err(|_| {
        Failure::new(
            "conflict",
            "Could not save the reviewed file. Check for external edits and the 2 MiB editor limit.",
        )
    })?;
    Ok(file.clone())
}
