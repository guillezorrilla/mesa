//! The Rust port of `src/lib/yaml-text.ts`, over the unit's Document.
//!
//! Return `Err` where the source throws: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

use crate::{Document, Js, ToJsError, parse_document, write_text};
use serde_json::{Value, json};

/// `yamlDocument(file, text)`: the document, or core's invalid_config at the first error's line
/// and column.
fn document(file: &str, text: &str) -> Result<Document, String> {
    let doc = parse_document(text);
    if let Some(u) = &doc.unsupported {
        return Err(format!("unsupported: {u}"));
    }
    if let Some(e) = doc.errors.first() {
        let at = e
            .at()
            .map(|p| format!(" at line {}, column {}", p.line, p.col))
            .unwrap_or_default();
        return Err(format!("{file}: not valid YAML{at}"));
    }
    Ok(doc)
}

fn value(doc: &Document) -> Result<Value, String> {
    match doc.to_js() {
        Ok(js) => Ok(js.to_value()),
        Err(ToJsError::Reference(m)) => Err(format!("ReferenceError: {m}")),
        Err(ToJsError::Unsupported(m)) => Err(format!("unsupported: {m}")),
        Err(ToJsError::Error(m)) => Err(m),
    }
}

/// A value as the bridge sends it (its markers read), as JS holds it; `None` for undefined.
fn js_of(v: &Value) -> Result<Option<Js>, String> {
    Ok(Some(match v {
        Value::Null => Js::Null,
        Value::Bool(b) => Js::Bool(*b),
        Value::Number(n) => Js::Num(n.as_f64().ok_or("a number past f64")?),
        Value::String(s) => Js::Str(s.encode_utf16().collect()),
        Value::Array(items) => Js::Arr(
            items
                .iter()
                .map(|x| js_of(x)?.ok_or_else(|| "unsupported: undefined in an array".to_string()))
                .collect::<Result<_, _>>()?,
        ),
        Value::Object(map) if map.len() == 1 => {
            let (k, x) = map.iter().next().unwrap(); // INFALLIBLE: the guard checked len() == 1
            match (k.as_str(), x) {
                ("$undefined", _) => return Ok(None),
                ("$utf16", Value::Array(units)) => Js::Str(
                    units
                        .iter()
                        .map(|u| u.as_u64().and_then(|u| u16::try_from(u).ok()))
                        .collect::<Option<_>>()
                        .ok_or("a bad $utf16")?,
                ),
                ("$num", Value::String(n)) => Js::Num(match n.as_str() {
                    "NaN" => f64::NAN,
                    "Infinity" => f64::INFINITY,
                    "-Infinity" => f64::NEG_INFINITY,
                    "-0" => -0.0,
                    _ => return Err(format!("a bad $num {n}")),
                }),
                ("$object", Value::Object(inner)) => object(inner)?,
                (m, _) if m.starts_with('$') && m != "$" => {
                    return Err(format!("unsupported: a {m} value"));
                }
                _ => object(map)?,
            }
        }
        Value::Object(map) => object(map)?,
    }))
}

/// A plain object: undefined values left out, as `YAMLMap.from` leaves them.
fn object(map: &serde_json::Map<String, Value>) -> Result<Js, String> {
    let mut entries = Vec::new();
    for (k, x) in map {
        if let Some(v) = js_of(x)? {
            entries.push((k.encode_utf16().collect(), v));
        }
    }
    Ok(Js::Obj(entries))
}

/// Port of `yamlValue` (`src/lib/yaml-text.ts:21`).
pub fn yaml_value(file: String, text: String) -> Result<serde_json::Value, String> {
    value(&document(&file, &text)?)
}

/// Port of `setYamlText` (`src/lib/yaml-text.ts:27`).
pub fn set_yaml_text(
    file: String,
    text: String,
    dotted: String,
    value: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let mut doc = document(&file, &text)?;
    let keys: Vec<&str> = dotted.split('.').collect();
    doc.set_path(&keys, js_of(&value)?.as_ref())?;
    let mut after = self::value(&doc)?;
    undefine_holes(doc.contents.as_ref(), &keys, &mut after);
    Ok(json!({ "value": after, "text": doc.to_string()? }))
}

/// toJS reads a sparse array's empty slot as undefined: the unit's Js has no undefined, so the
/// slots `seq.set` left along the edited path are marked here. Only that path can hold them.
pub fn undefine_holes(node: Option<&crate::Node>, keys: &[&str], value: &mut Value) {
    let Some(node) = node else { return };
    let (key, rest) = match keys.split_first() {
        Some(k) => k,
        None => return,
    };
    match (&node.kind, value) {
        (crate::Kind::Seq(items), Value::Array(out)) => {
            for (item, v) in items.iter().zip(out.iter_mut()) {
                if item.hole {
                    *v = json!({ "$undefined": true });
                }
            }
            if let Some(i) = crate::edit::item_index(key)
                && let (Some(n), Some(v)) = (items.get(i), out.get_mut(i))
            {
                undefine_holes(Some(n), rest, v);
            }
        }
        (crate::Kind::Map(pairs), Value::Object(out)) => {
            let k: Vec<u16> = key.encode_utf16().collect();
            let pair = pairs.iter().find(
                |p| matches!(&p.key.kind, crate::Kind::Scalar(s) if s.value == crate::YamlValue::Str(k.clone())),
            );
            if let (Some(p), Some(v)) = (pair, out.get_mut(*key)) {
                undefine_holes(p.value.as_ref(), rest, v);
            }
        }
        _ => {}
    }
}

/// Port of `yamlText` (`src/lib/yaml-text.ts:53`).
pub fn yaml_text(data: serde_json::Value, header: Option<String>) -> Result<String, String> {
    let data = js_of(&data)?.ok_or("unsupported: undefined data")?;
    write_text(&data, header.as_deref())
}
