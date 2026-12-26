//! YAML as core reads and writes it, over rust/crates/yaml (the `yaml` package's port, 2.9.1):
//! lib/yaml-file.ts's readDocument, readYaml and setPath, writeYaml's text, the package's `parse`
//! and `stringify` for frontmatter, all with the package's core schema, errors and output. A
//! document the port declines (a YAML 1.1 tag past !!str, !!timestamp and !!binary, a cyclic
//! value an alias inside its own anchor makes) reads as invalid; a Date, Buffer, Map or Set value
//! or a number serde_json cannot hold reads as null.

use std::path::Path;

use serde_json::{Number, Value};

use crate::cli::output::Failure;

/// A parsed document, to read and to change as core's Document does, with the paths changed.
pub struct Doc(::yaml::Document, Vec<Vec<String>>);

/// `parse(text)`: the one document's value; `None` where it throws.
pub fn parse(text: &str) -> Option<Value> {
    caught(text).ok()
}

/// `parse(text)` as a caller that catches it sees it: the value, or the message of what it
/// throws (the first error, prettified, or toJS's), held as js_json::text_of holds a JS string.
/// A warning, which Node prints with its pid, is left unsaid; YAML the port declines reads as an
/// error.
pub fn caught(text: &str) -> Result<Value, String> {
    use ::yaml::ToJsError::{Error, Reference, Unsupported};
    let doc = ::yaml::parse_document(text);
    if let Some(what) = &doc.unsupported {
        return Err(format!("not valid YAML ({what})"));
    }
    if let Some(e) = doc.errors.first() {
        return Err(pretty(text, e, &doc.line_starts).unwrap_or_else(|| e.message.clone()));
    }
    match doc.to_js() {
        Ok(js) => Ok(value_of(&js)),
        Err(Reference(message) | Error(message)) => {
            Err(crate::shared::formats::js_json::hold(&message))
        }
        Err(Unsupported(what)) => Err(format!("not valid YAML ({what})")),
    }
}

/// errors.ts `prettifyError`: the message, where it is, and the source line under a caret, in
/// UTF-16 units as JS counts them, held as js_json::text_of holds a JS string (a line cut at 80
/// units or an escape quoted through a surrogate pair leaves half of one).
fn pretty(text: &str, e: &::yaml::YamlError, starts: &[usize]) -> Option<String> {
    const ELLIPSIS: u16 = 0x2026;
    let [at, end] = e.line_pos?;
    let (line, col) = (at.line, at.col);
    let src: Vec<u16> = text.encode_utf16().collect();
    let slice = |from: usize, to: Option<usize>| {
        src.get(from..to.unwrap_or(src.len())).map(<[u16]>::to_vec)
    };
    let mut message: Vec<u16> = match &e.units {
        Some(units) => units.clone(),
        None => e.message.encode_utf16().collect(),
    };
    message.extend(format!(" at line {line}, column {col}").encode_utf16());
    let mut ci = col.checked_sub(1)?;
    let mut shown = slice(
        *starts.get(line.checked_sub(1)?)?,
        starts.get(line).copied(),
    )?;
    while matches!(shown.last(), Some(10 | 13)) {
        shown.pop();
    }
    if ci >= 60 && shown.len() > 80 {
        let trim = (ci - 39).min(shown.len() - 79);
        shown = std::iter::once(ELLIPSIS)
            .chain(shown[trim..].iter().copied())
            .collect();
        ci = ci + 1 - trim;
    }
    if shown.len() > 80 {
        shown.truncate(79);
        shown.push(ELLIPSIS);
    }
    if line > 1 && shown[..ci.min(shown.len())].iter().all(|&c| c == 32) {
        let mut prev = slice(starts[line - 2], Some(starts[line - 1]))?;
        if prev.len() > 80 {
            prev.truncate(79);
            prev.extend([ELLIPSIS, 10]);
        }
        prev.extend(shown);
        shown = prev;
    }
    if shown.iter().any(|&c| c != 32) {
        let count = if end.line == line && end.col > col {
            (end.col - col).min(80usize.saturating_sub(ci)).max(1)
        } else {
            1
        };
        let pointer = format!("{}{}", " ".repeat(ci), "^".repeat(count));
        message.extend(":\n\n".encode_utf16());
        message.extend(shown);
        message.extend(format!("\n{pointer}\n").encode_utf16());
    }
    Some(crate::shared::formats::js_json::key_of(&message))
}

/// readDocument(file) on its text: the document, or core's invalid_config at the package's line
/// and column of the first error.
pub fn document(file: &Path, text: &str) -> Result<Doc, Failure> {
    let doc = ::yaml::parse_document(text);
    if let Some(what) = &doc.unsupported {
        return Err(declined(file, what));
    }
    if let Some(e) = doc.errors.first() {
        let at = e
            .at()
            .map(|p| format!(" at line {}, column {}", p.line, p.col))
            .unwrap_or_default();
        let message = format!("{}: not valid YAML{at}", file.display());
        return Err(Failure::new("invalid_config", message));
    }
    Ok(Doc(doc, Vec::new()))
}

/// A document in YAML the `yaml` port declines (a YAML 1.1 tag past !!str, !!timestamp and
/// !!binary, a cyclic alias), which no file Mesa writes holds: refused as core refuses a file
/// that does not read.
fn declined(file: &Path, what: &str) -> Failure {
    let message = format!("{}: not valid YAML ({what})", file.display());
    Failure::new("invalid_config", message)
}

/// readYaml's read: `readDocument(file).toJS()`; what toJS throws (an unresolved alias) is the
/// error core reports as internal.
pub fn read(file: &Path, text: &str) -> Result<Value, Failure> {
    use ::yaml::ToJsError::{Error, Reference, Unsupported};
    match document(file, text)?.0.to_js() {
        Ok(js) => Ok(value_of(&js)),
        Err(Reference(message) | Error(message)) => Err(Failure::new("internal", message)),
        Err(Unsupported(what)) => Err(declined(file, &what)),
    }
}

/// The `yaml` package's `stringify(data)`, keys in JavaScript's order.
pub fn stringify(data: &Value) -> Option<String> {
    ::yaml::stringify(&js_of(&crate::shared::formats::js_json::as_js(data))).ok()
}

/// writeYaml's text: `stringify(data)`, with `header` as the comment before it, as the
/// UTF-8 writeFile and stdout give it (a lone surrogate as U+FFFD).
pub fn write(data: &Value, header: Option<&str>) -> String {
    String::from_utf16_lossy(&write_units(data, header))
}

/// `write`'s text as the UTF-16 units JS holds.
pub fn write_units(data: &Value, header: Option<&str>) -> Vec<u16> {
    // INFALLIBLE: a value built from JSON has no tag or alias, the only things stringify refuses.
    ::yaml::write_units(&js_of(data), header).expect("YAML of a JSON value")
}

impl Doc {
    /// `doc.toJS()`; an empty list slot an edit left (which JS reads as undefined) as
    /// js_json's undefined marker. `None` for a document with a map shaped like a marker, which
    /// readers here would take for one.
    pub fn value(&self) -> Option<Value> {
        fn marked(v: &Value) -> bool {
            crate::shared::formats::js_json::marker(v).is_some()
                || match v {
                    Value::Array(items) => items.iter().any(marked),
                    Value::Object(map) => map.values().any(marked),
                    _ => false,
                }
        }
        let mut value = value_of(&self.0.to_js().ok()?);
        if marked(&value) {
            return None;
        }
        for keys in &self.1 {
            ::yaml::port::undefine_holes(self.0.contents.as_ref(), &refs(keys), &mut value);
        }
        Some(value)
    }

    /// `doc.toString()`: the text, comments and styles kept.
    pub fn text(&self) -> Option<String> {
        self.0.to_string().ok()
    }

    /// setPath's change (yaml-text.ts `setYamlText`): `keys` set to `value`, or removed with
    /// the maps that leaves empty when it is `None`.
    pub fn set(&mut self, keys: &[String], value: Option<&Value>) -> Option<()> {
        self.0
            .set_path(&refs(keys), value.map(js_of).as_ref())
            .ok()?;
        self.1.push(keys.to_vec());
        Some(())
    }
}

fn refs(keys: &[String]) -> Vec<&str> {
    keys.iter().map(String::as_str).collect()
}

/// A JS value as serde_json holds it: a number it cannot hold (Infinity, NaN) as null, as
/// JSON.stringify writes it, a lone surrogate as U+FFFD, and a !!timestamp's Date, a !!binary's
/// Buffer, an !!omap's Map or a !!set's Set, which no Mesa file holds, as null.
fn value_of(js: &::yaml::Js) -> Value {
    use ::yaml::Js;
    match js {
        Js::Num(n) if n.is_finite() => crate::shared::formats::js_json::number(*n),
        Js::Bool(b) => Value::Bool(*b),
        Js::Str(units) => Value::String(String::from_utf16_lossy(units)),
        Js::Arr(items) => Value::Array(items.iter().map(value_of).collect()),
        Js::Obj(entries) => Value::Object(
            entries
                .iter()
                .map(|(k, v)| (String::from_utf16_lossy(k), value_of(v)))
                .collect(),
        ),
        Js::Null
        | Js::Num(_)
        | Js::Undefined
        | Js::Date(_)
        | Js::Buffer(_)
        | Js::Map(_)
        | Js::Set(_) => Value::Null,
    }
}

/// `value` as JS holds it, its objects' keys in JS's order.
fn js_of(value: &Value) -> ::yaml::Js {
    use crate::shared::formats::js_json::{Marker, marker};
    use ::yaml::Js;
    match marker(value) {
        Some(Marker::Utf16(units)) => Js::Str(units),
        Some(Marker::Num(n)) => Js::Num(n),
        // stringify leaves an undefined property out (js_plain) and writes it in a list as null.
        Some(Marker::Undefined) => Js::Null,
        Some(Marker::Object(map)) => js_plain(&Value::Object(map.clone())),
        None => js_plain(value),
    }
}

/// `js_of` of a value that is no marker.
fn js_plain(value: &Value) -> ::yaml::Js {
    use crate::shared::formats::js_json::{Marker, marker};
    use ::yaml::Js;
    match value {
        Value::Null => Js::Null,
        Value::Bool(b) => Js::Bool(*b),
        Value::Number(n) => Js::Num(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => Js::Str(s.encode_utf16().collect()),
        Value::Array(items) => Js::Arr(items.iter().map(js_of).collect()),
        Value::Object(map) => Js::Obj(
            crate::shared::formats::js_json::object_order(map.clone())
                .iter()
                .filter(|(_, v)| !matches!(marker(v), Some(Marker::Undefined)))
                .map(|(k, v)| (crate::shared::formats::js_json::key_units(k), js_of(v)))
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
mod twin {
    /// The fuzz twin of `write` against core's yamlText: `YAMLW_TWIN=<cases.jsonl>`, each
    /// `[JSON of the data, the text or null where it throws]`.
    #[test]
    #[ignore]
    fn write_against_core() {
        let path = std::env::var("YAMLW_TWIN").unwrap();
        let (mut ok, mut unsure, mut bad) = (0, 0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (data, node): (String, Option<String>) = serde_json::from_str(line).unwrap();
            let data = crate::shared::formats::js_json::parse_js(&data).unwrap();
            let node = node.map(|t| {
                crate::shared::formats::js_json::units(
                    &crate::shared::formats::js_json::parse_js(&t).unwrap(),
                )
                .unwrap()
            });
            let written = super::write_units(&data, None);
            match (written, node) {
                (_, None) => unsure += 1,
                (got, Some(node)) if got == node => ok += 1,
                (got, node) => bad.push(format!("{data}: rust {got:?} node {node:?}")),
            }
        }
        eprintln!(
            "{}",
            serde_json::json!({"ok": ok, "unsure": unsure, "bad": bad.len()})
        );
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(6)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn writes_markers_as_stringify_does() {
        // stringify({a: lone+'x', n: -0, inf: Infinity, nan: NaN, l: [undefined, 1], u: undefined, e: '\u{1F600}'+lone}) (2.9.1).
        let data = json!({
            "a": ::js_json::string(&[0xd800, 0x78]),
            "n": ::js_json::number(-0.0),
            "inf": ::js_json::number(f64::INFINITY),
            "nan": ::js_json::number(f64::NAN),
            "l": [::js_json::undefined(), 1],
            "u": ::js_json::undefined(),
            "e": ::js_json::string(&[0xd83d, 0xde00, 0xd800]),
        });
        let bs = '\\';
        assert_eq!(
            write(&data, None),
            format!(
                "a: \"{bs}ud800x\"\nn: -0\ninf: .inf\nnan: .nan\nl:\n  - null\n  - 1\ne: \"\u{1F600}{bs}ud800\"\n"
            )
        );
    }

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
    fn throws_what_parse_throws() {
        // The yaml package's messages, recorded from parse(text) (2.9.1).
        let cases = [
            (
                "{a: 1",
                "Flow map must end with a } at line 1, column 6:\n\n{a: 1\n     ^\n",
            ),
            (
                "a: b: c\n",
                "Nested mappings are not allowed in compact mappings at line 1, column 4:\n\na: b: c\n   ^\n",
            ),
            (
                "x: 1\nx: 2\n",
                "Map keys must be unique at line 2, column 1:\n\nx: 1\nx: 2\n^\n",
            ),
            (
                "\"a\n",
                "Missing closing \"quote at line 2, column 1:\n\n\"a\n\n^\n",
            ),
            (
                "a:\n  - b\n c: d\n",
                "All mapping items must start at the same column at line 3, column 1:\n\n  - b\n c: d\n^\n",
            ),
            (
                "x: [1, 2]]\n",
                "Unexpected flow-seq-end token in YAML stream: \"]\" at line 1, column 10:\n\nx: [1, 2]]\n         ^\n",
            ),
            (
                "k: vvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvv : wwwwwwwwwwwwwwwwwwwwwwwwwwwwww\n",
                "Nested mappings are not allowed in compact mappings at line 1, column 4:\n\nk: vvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvvv : www\u{2026}\n   ^\n",
            ),
            (
                "\n\n  - a\nb: 1\n",
                "Unexpected scalar at node end at line 4, column 1:\n\n  - a\nb: 1\n^\n",
            ),
            (
                "a: 1\nqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq\n- x\n",
                "Implicit keys need to be on a single line at line 2, column 1:\n\na: 1\nqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqqq\u{2026}\n^\n",
            ),
            (
                "\u{e9}: [\n",
                "Flow sequence in block collection must be sufficiently indented and end with a ] at line 2, column 1:\n\n\u{e9}: [\n\n^\n",
            ),
            (
                "a: &x 1\nb: *y\n",
                "Unresolved alias (the anchor must be set before the alias): y",
            ),
            (
                "key: \"zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz\n",
                "Missing closing \"quote at line 2, column 1:\n\nkey: \"zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz\u{2026}\n\n^\n",
            ),
        ];
        for (text, message) in cases {
            assert_eq!(caught(text), Err(message.to_owned()), "{text:?}");
        }
    }

    #[test]
    fn words_a_parse_error_as_core() {
        let Err(failure) = document(Path::new("/p/config.yaml"), "a: 1\nb: [1\n") else {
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
        let Ok(mut doc) = document(Path::new("c.yaml"), text) else {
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
    fn reads_an_empty_list_slot_as_undefined() {
        let Ok(mut doc) = document(Path::new("c.yaml"), "a: [p]\n") else {
            panic!()
        };
        doc.set(&["a".into(), "2".into()], Some(&json!("v")))
            .unwrap();
        assert_eq!(doc.text().unwrap(), "a: [ p, null, v ]\n");
        assert_eq!(
            doc.value(),
            Some(json!({"a": ["p", {"$undefined": true}, "v"]}))
        );
    }

    #[test]
    fn writes_the_config_init_writes() {
        let text = include_str!("../../../fixtures/config.yaml");
        let value = parse(text).unwrap();
        let body = text.split_once("\n\n").map_or(text, |(_, b)| b);
        assert_eq!(write(&value, None), body);
        let v = json!({"a": "true", "b": "", "c": "1.5", "d": "x: y", "e": "it's \"q\"", "f": "- a", "g": [], "h": {}});
        assert_eq!(
            write(&v, Some("hi")),
            "# hi\n\na: \"true\"\nb: \"\"\nc: \"1.5\"\nd: \"x: y\"\ne: it's \"q\"\nf: \"- a\"\ng: []\nh: {}\n"
        );
    }
}
