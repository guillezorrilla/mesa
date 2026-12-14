//! YAML files as core reads them (lib/yaml-file.ts: the `yaml` package's `parseDocument` and
//! `toJS`, YAML 1.2 core schema), for the shapes Mesa writes and a person plausibly edits: block and
//! flow maps and lists, plain, quoted and block scalars, comments. Anything the two parsers could
//! read differently is `None`, for the original: a parse error (core names its line), several
//! documents, a directive, a tag, an anchor or alias, a duplicate or non-text key, and a plain
//! scalar the core schema reads as other than JSON's null, true, false, a JSON number or text.

use serde_json::{Map, Number, Value};
use yaml_rust2::parser::{Event, EventReceiver, Parser};
use yaml_rust2::scanner::TScalarStyle;

/// The one document in `text` as JSON, as `parseDocument(text).toJS()` gives it.
pub fn parse(text: &str) -> Option<Value> {
    read(text, Build::default())
}

/// `parse`, with the style each scalar value is written in, by its path of keys and list indexes:
/// what a `parseDocument` node keeps (Scalar.type).
pub fn parse_styled(text: &str) -> Option<(Value, Styles)> {
    let mut build = Build {
        styles: Some(Vec::new()),
        ..Build::default()
    };
    let value = read_into(text, &mut build)?;
    Some((value, build.styles?))
}

pub type Styles = Vec<(Vec<String>, crate::yaml_out::Style)>;

/// `parse` for a note's frontmatter, where only its shape and its `locked` matter: a value the core
/// schema reads as a number this port does not (`2026-01-02T03:04`, `007`) is null here.
pub fn parse_shape(text: &str) -> Option<Value> {
    read(
        text,
        Build {
            numbers_as_null: true,
            ..Build::default()
        },
    )
}

fn read(text: &str, mut build: Build) -> Option<Value> {
    read_into(text, &mut build)
}

fn read_into(text: &str, build: &mut Build) -> Option<Value> {
    if text.lines().any(|line| line.starts_with('%')) {
        return None;
    }
    Parser::new_from_str(text).load(build, true).ok()?;
    if build.refused || build.documents != 1 || !build.stack.is_empty() {
        return None;
    }
    build.done.take()
}

#[derive(Default)]
struct Build {
    /// Open maps and lists; a map's slot holds the key read and not yet given a value.
    stack: Vec<(Value, Option<String>)>,
    done: Option<Value>,
    documents: usize,
    /// `parse_shape`: a value that is another number (`other_number`) reads as null.
    numbers_as_null: bool,
    refused: bool,
    /// `parse_styled`: each scalar value's path and style.
    styles: Option<Styles>,
}

impl Build {
    fn put(&mut self, value: Value) {
        let Some((node, key)) = self.stack.last_mut() else {
            self.done = Some(value);
            return;
        };
        match node {
            Value::Array(items) => items.push(value),
            Value::Object(map) => match key.take() {
                Some(k) => {
                    map.insert(k, value);
                }
                // A key that is a map or a list.
                None => self.refused = true,
            },
            _ => self.refused = true,
        }
    }

    /// The path of keys and list indexes the next value goes to.
    fn path(&self) -> Vec<String> {
        self.stack
            .iter()
            .map(|(node, key)| match node {
                Value::Array(items) => items.len().to_string(),
                _ => key.clone().unwrap_or_default(),
            })
            .collect()
    }

    /// A scalar where a map wants its next key: text, once per map.
    fn key(&mut self, value: &Value) -> bool {
        let Some((Value::Object(map), key @ None)) = self.stack.last_mut() else {
            return false;
        };
        match value {
            Value::String(k) if !map.contains_key(k) && k != "<<" => *key = Some(k.clone()),
            _ => self.refused = true,
        }
        true
    }
}

impl EventReceiver for Build {
    fn on_event(&mut self, event: Event) {
        match event {
            Event::DocumentStart => self.documents += 1,
            Event::Scalar(text, style, anchor, tag) => {
                if anchor != 0 || tag.is_some() {
                    self.refused = true;
                    return;
                }
                let wants_key = matches!(self.stack.last(), Some((Value::Object(_), None)));
                let lenient = self.numbers_as_null
                    && !wants_key
                    && matches!(style, TScalarStyle::Plain)
                    && other_number(&text);
                let Some(value) = scalar(text, style).or(lenient.then_some(Value::Null)) else {
                    self.refused = true;
                    return;
                };
                if !self.key(&value) {
                    use crate::yaml_out::Style;
                    let path = self.path();
                    if let Some(styles) = &mut self.styles {
                        let style = match style {
                            TScalarStyle::SingleQuoted => Style::Single,
                            TScalarStyle::DoubleQuoted => Style::Double,
                            TScalarStyle::Literal => Style::Literal,
                            TScalarStyle::Folded => Style::Folded,
                            _ => Style::Plain,
                        };
                        styles.push((path, style));
                    }
                    self.put(value);
                }
            }
            Event::SequenceStart(anchor, ref tag) | Event::MappingStart(anchor, ref tag) => {
                if anchor != 0
                    || tag.is_some()
                    || self
                        .stack
                        .last()
                        .is_some_and(|(n, k)| n.is_object() && k.is_none())
                {
                    self.refused = true;
                }
                let empty = if matches!(event, Event::SequenceStart(..)) {
                    Value::Array(Vec::new())
                } else {
                    Value::Object(Map::new())
                };
                self.stack.push((empty, None));
            }
            Event::SequenceEnd | Event::MappingEnd => {
                if let Some((node, _)) = self.stack.pop() {
                    self.put(node);
                }
            }
            Event::Alias(_) => self.refused = true,
            _ => {}
        }
    }
}

/// A scalar's value under the core schema; `None` for one this port does not read as core does.
fn scalar(text: String, style: TScalarStyle) -> Option<Value> {
    if !matches!(style, TScalarStyle::Plain) {
        return Some(Value::String(text));
    }
    // An indicator yaml-rust2 lets start a plain scalar in a flow (`[|]`), which yaml refuses.
    if text.starts_with(['|', '>', '@', '`', '%']) {
        return None;
    }
    match text.as_str() {
        "" | "~" | "null" => return Some(Value::Null),
        "true" => return Some(Value::Bool(true)),
        "false" => return Some(Value::Bool(false)),
        "Null" | "NULL" | "True" | "TRUE" | "False" | "FALSE" => return None,
        _ => {}
    }
    if is_json_number(&text) {
        return number(text.parse().ok()?);
    }
    if other_number(&text) {
        return None;
    }
    Some(Value::String(text))
}

/// A plain scalar the core schema reads as a number that is not written as JSON writes one:
/// `+1`, `007`, `.5`, `1.`, `1E+2`, `0x1f`, `0o17`, `.inf`, `.nan` (yaml's int, float and their
/// hex, octal, infinity and NaN forms). Anything else plain is text.
fn other_number(text: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(hex) = text.strip_prefix("0x") {
        return !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    if let Some(oct) = text.strip_prefix("0o") {
        return !oct.is_empty() && oct.bytes().all(|b| (b'0'..=b'7').contains(&b));
    }
    if matches!(text, ".nan" | ".NaN" | ".NAN") {
        return true;
    }
    let t = text.strip_prefix(['-', '+']).unwrap_or(text);
    if matches!(t, ".inf" | ".Inf" | ".INF") {
        return true;
    }
    // [-+]?(\.[0-9]+|[0-9]+(\.[0-9]*)?)([eE][-+]?[0-9]+)?
    let (mantissa, exponent) = match t.find(['e', 'E']) {
        Some(i) => (&t[..i], Some(&t[i + 1..])),
        None => (t, None),
    };
    let mantissa_ok = match mantissa.split_once('.') {
        Some((int, frac)) => {
            (int.is_empty() && digits(frac)) || (digits(int) && (frac.is_empty() || digits(frac)))
        }
        None => digits(mantissa),
    };
    let exponent_ok = exponent.is_none_or(|e| digits(e.strip_prefix(['-', '+']).unwrap_or(e)));
    mantissa_ok && exponent_ok
}

fn is_json_number(t: &str) -> bool {
    let t = t.strip_prefix('-').unwrap_or(t);
    let (int, rest) = t.split_at(t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len()));
    if int.is_empty() || (int.len() > 1 && int.starts_with('0')) {
        return false;
    }
    let rest = match rest.strip_prefix('.') {
        Some(r) => {
            let digits = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
            if digits == 0 {
                return false;
            }
            &r[digits..]
        }
        None => rest,
    };
    match rest.strip_prefix(['e', 'E']) {
        None => rest.is_empty(),
        Some(e) => {
            let e = e.strip_prefix(['-', '+']).unwrap_or(e);
            !e.is_empty() && e.bytes().all(|c| c.is_ascii_digit())
        }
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
    fn reads_what_core_writes() {
        let text = "# header\n\nvault: \"/v\"\nskills:\n  - mesa\nempty: []\nmap: {}\nn: 0.7\nk: 5\nmode: off\nf: '\"x\", y'\nr: >-\n  one\n  two\n\n\n  three\n";
        assert_eq!(
            parse(text),
            Some(
                json!({"vault": "/v", "skills": ["mesa"], "empty": [], "map": {}, "n": 0.7, "k": 5, "mode": "off", "f": "\"x\", y", "r": "one two\n\nthree"})
            )
        );
    }

    #[test]
    fn refuses_what_it_could_read_apart() {
        for text in [
            "a: 1\na: 2",
            "a: &x 1\nb: *x",
            "a: !!str 1",
            "a: True",
            "a: 0x1f",
            "a: .5",
            "a: +1",
            "a: 007",
            "--- 1\n--- 2",
            "%YAML 1.1\n---\na: on",
            "a: [1",
            "a: [|]",
            "a: {b: @}",
            "? [a]\n: 1",
            "a: 1e300",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
        assert_eq!(parse(""), None);
        assert_eq!(parse("a:\nb: ~"), Some(json!({"a": null, "b": null})));
    }
}
