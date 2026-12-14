//! YAML as core reads and writes it, over packages/core/rust/yaml (the `yaml` package's port, 2.9.1):
//! lib/yaml-file.ts's readDocument, readYaml and setPath, writeYaml's text, the package's `parse`
//! and `stringify` for frontmatter, all with the package's core schema, errors and output. `None`
//! is the original's: a document the port declines (YAML 1.1, a tag it leaves out), a value
//! serde_json cannot hold (Infinity, NaN, a lone surrogate), or what yaml throws whose words core
//! takes from the package (a parse error `parse` throws, an edit through a scalar).

use std::path::Path;

use serde_json::{Number, Value};

use crate::output::Failure;

/// A parsed document, to read and to change as core's Document does.
pub struct Doc(::yaml::Document);

/// `parse(text)`: the one document's value; `None` where it throws on an error, or warns.
pub fn parse(text: &str) -> Option<Value> {
    let doc = ::yaml::parse_document(text);
    if doc.unsupported.is_some() || !doc.errors.is_empty() || !doc.warnings.is_empty() {
        return None;
    }
    Doc(doc).value()
}

/// `parse` for a note's frontmatter, where only its shape and its `locked` matter: a number
/// serde_json cannot hold (`.inf`, `.nan`) is null here.
pub fn parse_shape(text: &str) -> Option<Value> {
    let doc = ::yaml::parse_document(text);
    if doc.unsupported.is_some() || !doc.errors.is_empty() || !doc.warnings.is_empty() {
        return None;
    }
    value_of(&doc.to_js().ok()?, true)
}

/// readDocument(file) on its text: the document, or core's invalid_config at the package's line
/// and column of the first error.
pub fn document(file: &Path, text: &str) -> Option<Result<Doc, Failure>> {
    let doc = ::yaml::parse_document(text);
    if doc.unsupported.is_some() {
        return None;
    }
    if let Some(e) = doc.errors.first() {
        let at = e
            .at()
            .map(|p| format!(" at line {}, column {}", p.line, p.col))
            .unwrap_or_default();
        let message = format!("{}: not valid YAML{at}", file.display());
        return Some(Err(Failure::new("invalid_config", message)));
    }
    Some(Ok(Doc(doc)))
}

/// readYaml's read: `readDocument(file).toJS()`; what toJS throws (an unresolved alias) is the
/// error core reports as internal.
pub fn read(file: &Path, text: &str) -> Option<Result<Value, Failure>> {
    use ::yaml::ToJsError::{Error, Reference};
    Some(match document(file, text)? {
        Ok(doc) => match doc.0.to_js() {
            Ok(js) => Ok(value_of(&js, false)?),
            Err(Reference(message) | Error(message)) => Err(Failure::new("internal", message)),
            Err(_) => return None,
        },
        Err(failure) => Err(failure),
    })
}

/// writeYaml's text: `stringify(data)`, with `header` as the comment before it.
pub fn write(data: &Value, header: Option<&str>) -> Option<String> {
    let mut doc = ::yaml::parse_document(&::yaml::stringify(&js_of(data)).ok()?);
    if let Some(h) = header {
        doc.comment_before = Some(format!(" {h}"));
    }
    doc.to_string().ok()
}

impl Doc {
    /// `doc.toJS()`.
    pub fn value(&self) -> Option<Value> {
        value_of(&self.0.to_js().ok()?, false)
    }

    /// `doc.toString()`: the text, comments and styles kept.
    pub fn text(&self) -> Option<String> {
        self.0.to_string().ok()
    }

    /// setPath's change (yaml-text.ts `setYamlText`): `keys` set to `value`, or removed with
    /// the maps that leaves empty when it is `None`.
    pub fn set(&mut self, keys: &[String], value: Option<&Value>) -> Option<()> {
        self.0.set_path(&refs(keys), value.map(js_of).as_ref()).ok()
    }
}

fn refs(keys: &[String]) -> Vec<&str> {
    keys.iter().map(String::as_str).collect()
}

/// A JS value as serde_json holds it; `lenient` reads a number it cannot hold as null.
fn value_of(js: &::yaml::Js, lenient: bool) -> Option<Value> {
    use ::yaml::Js;
    Some(match js {
        Js::Null => Value::Null,
        Js::Bool(b) => Value::Bool(*b),
        Js::Num(n) if n.is_finite() => crate::js_json::number(*n),
        Js::Num(_) if lenient => Value::Null,
        Js::Num(_) => return None,
        Js::Str(units) => Value::String(String::from_utf16(units).ok()?),
        Js::Arr(items) => Value::Array(
            items
                .iter()
                .map(|v| value_of(v, lenient))
                .collect::<Option<_>>()?,
        ),
        Js::Obj(entries) => Value::Object(
            entries
                .iter()
                .map(|(k, v)| Some((String::from_utf16(k).ok()?, value_of(v, lenient)?)))
                .collect::<Option<_>>()?,
        ),
    })
}

/// `value` as JS holds it, its objects' keys in JS's order.
fn js_of(value: &Value) -> ::yaml::Js {
    use ::yaml::Js;
    match value {
        Value::Null => Js::Null,
        Value::Bool(b) => Js::Bool(*b),
        Value::Number(n) => Js::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => Js::Str(s.encode_utf16().collect()),
        Value::Array(items) => Js::Arr(items.iter().map(js_of).collect()),
        Value::Object(map) => Js::Obj(
            crate::js_json::object_order(map.clone())
                .iter()
                .map(|(k, v)| (k.encode_utf16().collect(), js_of(v)))
                .collect(),
        ),
    }
}

/// A number as JS holds and prints it; `None` where JSON.stringify and serde_json write it apart.
pub fn number(n: f64) -> Option<Value> {
    if !n.is_finite() || n.abs() >= 1e21 || (n != 0.0 && n.abs() < 1e-6) {
        return None;
    }
    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        return Some(Value::Number(Number::from(n as i64)));
    }
    Number::from_f64(n).map(Value::Number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_what_core_reads() {
        let text = "# header\n\nvault: \"/v\"\nskills:\n  - mesa\nempty: []\nmap: {}\nn: 0.7\nk: 5\nmode: off\nf: '\"x\", y'\nr: >-\n  one\n  two\n\n\n  three\nhex: 0x1f\nt: True\na: &x 1\nb: *x\n";
        assert_eq!(
            parse(text),
            Some(
                json!({"vault": "/v", "skills": ["mesa"], "empty": [], "map": {}, "n": 0.7, "k": 5, "mode": "off", "f": "\"x\", y", "r": "one two\n\nthree", "hex": 31, "t": true, "a": 1, "b": 1})
            )
        );
        assert_eq!(parse(""), Some(Value::Null));
        assert_eq!(parse("a: [1"), None);
    }

    #[test]
    fn words_a_parse_error_as_core() {
        let Some(Err(failure)) = document(Path::new("/p/config.yaml"), "a: 1\nb: [1\n") else {
            panic!("an error")
        };
        assert_eq!(failure.code, "invalid_config");
        assert_eq!(
            failure.message,
            "/p/config.yaml: not valid YAML at line 3, column 1"
        );
    }

    #[test]
    fn keeps_comments_through_an_edit() {
        let text = "# Mesa config\n\nvault: ~/v # notes\nlogs: {}\n";
        let Some(Ok(mut doc)) = document(Path::new("c.yaml"), text) else {
            panic!()
        };
        doc.set(&["logs".into(), "panel".into()], Some(&json!(true)))
            .unwrap();
        doc.set(&["vault".into()], Some(&json!("~/w"))).unwrap();
        assert_eq!(
            doc.text().unwrap(),
            "# Mesa config\n\nvault: ~/w # notes\nlogs:\n  panel: true\n"
        );
    }

    #[test]
    fn writes_the_config_init_writes() {
        let text = include_str!("../fixtures/config.yaml");
        let value = parse(text).unwrap();
        let body = text.split_once("\n\n").map_or(text, |(_, b)| b);
        assert_eq!(write(&value, None).unwrap(), body);
        let v = json!({"a": "true", "b": "", "c": "1.5", "d": "x: y", "e": "it's \"q\"", "f": "- a", "g": [], "h": {}});
        assert_eq!(
            write(&v, Some("hi")).unwrap(),
            "# hi\n\na: \"true\"\nb: \"\"\nc: \"1.5\"\nd: \"x: y\"\ne: it's \"q\"\nf: \"- a\"\ng: []\nh: {}\n"
        );
    }
}
