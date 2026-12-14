//! doc/Document.ts and public-api.ts's parseDocument: a parsed document, its errors, and its
//! value as `toJS()` gives it.

#![forbid(unsafe_code)]

use crate::compose::Composer;
use crate::directives::Directives;
use crate::errors::{LinePos, YamlError, line_pos};
use crate::lexer::buffer;
use crate::nodes::{Kind, Node, Value};
use crate::parser::Parser;
use js_json::Js;

#[derive(Clone, Debug)]
pub struct Document {
    pub contents: Option<Node>,
    pub errors: Vec<YamlError>,
    pub warnings: Vec<YamlError>,
    pub comment: Option<String>,
    pub comment_before: Option<String>,
    pub directives: Directives,
    pub range: [usize; 3],
    /// What this port does not do in this document (a YAML 1.1 schema, a !!timestamp, ...):
    /// set, the document's value and edits are not yaml's.
    pub unsupported: Option<String>,
    /// The LineCounter's `lineStarts`, in UTF-16 units: where the parser saw each line begin.
    pub line_starts: Vec<usize>,
    /// A `%YAML 1.1` document: read with the yaml-1.1 schema; its edits and text are not ported.
    pub yaml11: bool,
}

impl Document {
    pub fn new(directives: Directives) -> Document {
        Document {
            contents: None,
            errors: Vec::new(),
            warnings: Vec::new(),
            comment: None,
            comment_before: None,
            directives,
            range: [0, 0, 0],
            unsupported: None,
            line_starts: Vec::new(),
            yaml11: false,
        }
    }
}

/// `parseDocument(source)`: the first document, its errors placed by line and column.
pub fn parse_document(source: &str) -> Document {
    let b = buffer(source);
    let n = b.len() - 3;
    let parser = Parser::parse(&b, n);
    let line_starts = parser.line_starts.clone();
    let mut docs = Composer::compose(&b, parser.out, n).into_iter();
    let mut doc = docs.next().expect("compose always yields a document"); // INFALLIBLE: compose yields at least one document, an empty one for empty text
    if let Some(second) = docs.next() {
        doc.errors.push(YamlError {
            code: "MULTIPLE_DOCS",
            pos: [second.range[0], second.range[1]],
            message: "Source contains multiple documents; please use YAML.parseAllDocuments()"
                .into(),
            warning: false,
            line_pos: None,
        });
    }
    for e in doc.errors.iter_mut().chain(doc.warnings.iter_mut()) {
        e.line_pos = Some([
            line_pos(&line_starts, e.pos[0]),
            line_pos(&line_starts, e.pos[1]),
        ]);
    }
    doc.line_starts = line_starts;
    doc
}

impl YamlError {
    /// `linePos[0]`.
    pub fn at(&self) -> Option<LinePos> {
        self.line_pos.map(|p| p[0])
    }
}

/// Why `toJS()` throws.
#[derive(Debug, PartialEq)]
pub enum ToJsError {
    /// A ReferenceError with this message.
    Reference(String),
    /// A value this port does not build (an alias to itself).
    Unsupported(String),
    /// An Error with this message, as writing a collection key can throw.
    Error(String),
}

struct Anchor<'n> {
    node: *const Node,
    name: &'n str,
    value: Option<Js>,
    count: usize,
    alias_count: usize,
}

struct ToJs<'n> {
    dirs: &'n Directives,
    /// Every anchored node and alias in document order, as `Alias.resolve` lists them.
    order: Vec<&'n Node>,
    anchors: Vec<Anchor<'n>>,
    /// The merge sources being read, a map merged into itself caught.
    merging: Vec<&'n Node>,
}

impl Document {
    /// `doc.toJS()`.
    pub fn to_js(&self) -> Result<Js, ToJsError> {
        if let Some(u) = &self.unsupported {
            return Err(ToJsError::Unsupported(u.clone()));
        }
        let Some(contents) = &self.contents else {
            return Ok(Js::Null);
        };
        let mut order = Vec::new();
        visit(contents, &mut order);
        let mut cx = ToJs {
            dirs: &self.directives,
            order,
            anchors: Vec::new(),
            merging: Vec::new(),
        };
        cx.node(contents)
    }
}

fn visit<'n>(node: &'n Node, out: &mut Vec<&'n Node>) {
    if matches!(node.kind, Kind::Alias(_)) || node.anchor.is_some() {
        out.push(node);
    }
    match &node.kind {
        Kind::Map(pairs) => {
            for p in pairs {
                visit(&p.key, out);
                if let Some(v) = &p.value {
                    visit(v, out);
                }
            }
        }
        Kind::Seq(items) => items.iter().for_each(|n| visit(n, out)),
        _ => {}
    }
}

impl<'n> ToJs<'n> {
    fn node(&mut self, node: &'n Node) -> Result<Js, ToJsError> {
        if let Kind::Alias(source) = &node.kind {
            return self.alias(node, source);
        }
        let anchored = node.anchor.is_some();
        if anchored {
            self.anchors.push(Anchor {
                node,
                name: node.anchor.as_deref().unwrap_or(""),
                value: None,
                count: 1,
                alias_count: 0,
            });
        }
        let value = match &node.kind {
            Kind::Scalar(_) if self.yaml11() && node.tag.is_none() && merge_key(node) => {
                // merge.js resolves it to a Symbol, which no JSON value holds.
                return Err(ToJsError::Unsupported("a merge key as a value".into()));
            }
            Kind::Scalar(s) => match &s.value {
                Value::Null => Js::Null,
                Value::Bool(b) => Js::Bool(*b),
                Value::Num(n) => Js::Num(*n),
                Value::Str(u) => Js::Str(u.clone()),
            },
            Kind::Seq(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.node(item)?);
                }
                Js::Arr(out)
            }
            Kind::Map(pairs) => {
                let mut entries: Vec<(Vec<u16>, Js)> = Vec::new();
                for p in pairs {
                    if self.yaml11() && merge_key(&p.key) {
                        // addMergeToJSMap: each source's keys defined where the map lacks them.
                        for source in self.merge_sources(p.value.as_ref())? {
                            for (k, v) in source {
                                let key = property_key(&k)?;
                                if !entries.iter().any(|(e, _)| *e == key) {
                                    set_key(&mut entries, key, v);
                                }
                            }
                        }
                        continue;
                    }
                    let key = match self.node(&p.key)? {
                        // addPairToJSMap's stringifyKey: a collection key is written as flow text.
                        Js::Arr(_) | Js::Obj(_) => {
                            let names = self.anchors.iter().map(|a| a.name.to_string()).collect();
                            crate::stringify::key_string(self.dirs, &p.key, names).map_err(|m| {
                                match m.strip_prefix("unsupported: ") {
                                    Some(u) => ToJsError::Unsupported(u.into()),
                                    None => ToJsError::Error(m),
                                }
                            })?
                        }
                        key => string_key(&key),
                    };
                    let value = match &p.value {
                        Some(v) => self.node(v)?,
                        None => Js::Null,
                    };
                    set_key(&mut entries, key, value);
                }
                Js::Obj(entries)
            }
            Kind::Alias(_) => unreachable!(), // INFALLIBLE: an alias returns at the top of node
        };
        if anchored
            && let Some(a) = self
                .anchors
                .iter_mut()
                .rev()
                .find(|a| std::ptr::eq(a.node, node))
        {
            a.value = Some(value.clone());
        }
        Ok(value)
    }

    /// Whether the document reads with the yaml-1.1 schema, whose merge tag is on by default.
    fn yaml11(&self) -> bool {
        self.dirs.explicit && self.dirs.version == "1.1"
    }

    /// `Alias.resolve(doc)`: the last node anchored with `source` before `alias`.
    fn resolve(&self, alias: &'n Node, source: &str) -> Option<&'n Node> {
        let mut found = None;
        for &n in &self.order {
            if std::ptr::eq(n, alias) {
                break;
            }
            if n.anchor.as_deref() == Some(source) {
                found = Some(n);
            }
        }
        found
    }

    /// `addMergeToJSMap`'s sources: the value (an alias resolved), or each item of a sequence,
    /// each a map read as `toJSON(null, ctx, Map)` (`map_entries`).
    fn merge_sources(&mut self, value: Option<&'n Node>) -> Result<Vec<Vec<(Js, Js)>>, ToJsError> {
        let value = value.map(|v| self.resolved(v));
        let items: Vec<Option<&'n Node>> = match value {
            Some(Some(Node {
                kind: Kind::Seq(items),
                ..
            })) => items.iter().map(|i| self.resolved(i)).collect(),
            other => vec![other.flatten()],
        };
        let mut sources = Vec::new();
        for item in items {
            let Some(
                source @ Node {
                    kind: Kind::Map(pairs),
                    ..
                },
            ) = item
            else {
                return Err(ToJsError::Error(
                    "Merge sources must be maps or map aliases".into(),
                ));
            };
            if self.merging.iter().any(|m| std::ptr::eq(*m, source)) {
                // JS recurses until its stack runs out.
                return Err(ToJsError::Unsupported(
                    "a merge of a map into itself".into(),
                ));
            }
            self.merging.push(source);
            let entries = self.map_entries(pairs);
            self.merging.pop();
            sources.push(entries?);
        }
        Ok(sources)
    }

    /// `node` with an alias resolved to its anchor (none where none is set before it).
    fn resolved(&self, node: &'n Node) -> Option<&'n Node> {
        match &node.kind {
            Kind::Alias(source) => self.resolve(node, source),
            _ => Some(node),
        }
    }

    /// `YAMLMap.toJSON(null, ctx, Map)`: the entries keyed by JS value (SameValueZero), a merge
    /// key's sources added where the map lacks their keys.
    fn map_entries(&mut self, pairs: &'n [crate::nodes::Pair]) -> Result<Vec<(Js, Js)>, ToJsError> {
        let mut out: Vec<(Js, Js)> = Vec::new();
        fn same(a: &Js, b: &Js) -> bool {
            match (a, b) {
                (Js::Num(x), Js::Num(y)) => x == y || (x.is_nan() && y.is_nan()),
                (Js::Str(x), Js::Str(y)) => x == y,
                (Js::Bool(x), Js::Bool(y)) => x == y,
                (Js::Null, Js::Null) => true,
                // A collection key is a new object each time.
                _ => false,
            }
        }
        for p in pairs {
            if self.yaml11() && merge_key(&p.key) {
                for source in self.merge_sources(p.value.as_ref())? {
                    for (k, v) in source {
                        if !out.iter().any(|(e, _)| same(e, &k)) {
                            out.push((k, v));
                        }
                    }
                }
                continue;
            }
            let key = self.node(&p.key)?;
            let value = match &p.value {
                Some(v) => self.node(v)?,
                None => Js::Null,
            };
            match out.iter_mut().find(|(e, _)| same(e, &key)) {
                Some(slot) => slot.1 = value,
                None => out.push((key, value)),
            }
        }
        Ok(out)
    }

    /// `Alias.toJSON`: the last node anchored with `source` before the alias, counted against
    /// yaml's `maxAliasCount` of 100.
    fn alias(&mut self, alias: &'n Node, source: &str) -> Result<Js, ToJsError> {
        let Some(found) = self.resolve(alias, source) else {
            return Err(ToJsError::Reference(format!(
                "Unresolved alias (the anchor must be set before the alias): {source}"
            )));
        };
        if !self.anchors.iter().any(|a| std::ptr::eq(a.node, found)) {
            self.node(found)?;
        }
        let i = self
            .anchors
            .iter()
            .rposition(|a| std::ptr::eq(a.node, found))
            .unwrap(); // INFALLIBLE: node(found) just above registered found as an anchor
        if self.anchors[i].value.is_none() {
            return Err(ToJsError::Unsupported(format!(
                "an alias inside its own anchor {}",
                self.anchors[i].name
            )));
        }
        self.anchors[i].count += 1;
        if self.anchors[i].alias_count == 0 {
            self.anchors[i].alias_count = self.alias_count(found);
        }
        if self.anchors[i].count * self.anchors[i].alias_count > 100 {
            return Err(ToJsError::Reference(
                "Excessive alias count indicates a resource exhaustion attack".into(),
            ));
        }
        Ok(self.anchors[i].value.clone().unwrap()) // INFALLIBLE: is_none returned above
    }

    /// `getAliasCount(doc, node, anchors)`.
    fn alias_count(&self, node: &'n Node) -> usize {
        match &node.kind {
            Kind::Alias(source) => {
                let mut found = None;
                for &n in &self.order {
                    if std::ptr::eq(n, node) {
                        break;
                    }
                    if n.anchor.as_deref() == Some(source) {
                        found = Some(n);
                    }
                }
                found
                    .and_then(|f| self.anchors.iter().rev().find(|a| std::ptr::eq(a.node, f)))
                    .map_or(0, |a| a.count * a.alias_count)
            }
            Kind::Map(pairs) => pairs
                .iter()
                .map(|p| {
                    self.alias_count(&p.key)
                        .max(p.value.as_ref().map_or(1, |v| self.alias_count(v)))
                })
                .max()
                .unwrap_or(0),
            Kind::Seq(items) => items.iter().map(|n| self.alias_count(n)).max().unwrap_or(0),
            Kind::Scalar(_) => 1,
        }
    }
}

/// merge.js `isMergeKey`'s key: a plain scalar `<<` (a quoted one is a string).
fn merge_key(node: &Node) -> bool {
    matches!(&node.kind, Kind::Scalar(s)
        if matches!(s.ty, None | Some(crate::nodes::ScalarType::Plain))
            && matches!(&s.value, Value::Str(u) if *u == [u16::from(b'<'), u16::from(b'<')]))
}

/// The property key `Object.defineProperty` makes of a merged map's JS key (ToPropertyKey).
fn property_key(key: &Js) -> Result<Vec<u16>, ToJsError> {
    Ok(match key {
        Js::Null => "null".encode_utf16().collect(),
        Js::Arr(_) | Js::Obj(_) => {
            return Err(ToJsError::Unsupported(
                "a collection key in a merge source".into(),
            ));
        }
        other => string_key(other),
    })
}

/// `stringifyKey(key, jsKey)` for a key that is not a collection.
fn string_key(key: &Js) -> Vec<u16> {
    match key {
        Js::Null => Vec::new(),
        Js::Bool(b) => (if *b { "true" } else { "false" }).encode_utf16().collect(),
        Js::Num(n) => js_number(*n).encode_utf16().collect(),
        Js::Str(s) => s.clone(),
        Js::Arr(_) | Js::Obj(_) => unreachable!("a collection key is written by key_string"), // INFALLIBLE: the caller matches collections first
    }
}

/// A JS object's own keys in V8's order: array indexes ascending first, then the rest as added;
/// a repeated key keeps its place and takes the new value.
pub fn set_key(entries: &mut Vec<(Vec<u16>, Js)>, key: Vec<u16>, value: Js) {
    if let Some(slot) = entries.iter_mut().find(|(k, _)| *k == key) {
        slot.1 = value;
        return;
    }
    match array_index(&key) {
        Some(i) => {
            let at = entries
                .iter()
                .position(|(k, _)| array_index(k).is_none_or(|j| j > i))
                .unwrap_or(entries.len());
            entries.insert(at, (key, value));
        }
        None => entries.push((key, value)),
    }
}

fn array_index(key: &[u16]) -> Option<u64> {
    if key.is_empty() || key.len() > 10 || (key.len() > 1 && key[0] == u16::from(b'0')) {
        return None;
    }
    let mut n: u64 = 0;
    for &c in key {
        if !(u16::from(b'0')..=u16::from(b'9')).contains(&c) {
            return None;
        }
        n = n * 10 + u64::from(c - u16::from(b'0'));
    }
    (n < 4_294_967_295).then_some(n)
}

/// `String(n)`: Number.prototype.toString as JS prints it.
pub fn js_number(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if n == 0.0 {
        return "0".into();
    }
    let sign = if n < 0.0 { "-" } else { "" };
    // Shortest round-trip digits and exponent, as V8 picks them.
    let sci = format!("{:e}", n.abs());
    let (mantissa, exp) = sci.split_once('e').unwrap(); // INFALLIBLE: Rust's {:e} always writes an e
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let e: i32 = exp.parse().unwrap(); // INFALLIBLE: Rust's {:e} exponent is an integer
    let point = e + 1;
    let body = if k <= point && point <= 21 {
        format!("{digits}{}", "0".repeat((point - k) as usize))
    } else if 0 < point && point <= 21 {
        format!(
            "{}.{}",
            &digits[..point as usize],
            &digits[point as usize..]
        )
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", "0".repeat((-point) as usize))
    } else {
        let exp = point - 1;
        let exp = if exp >= 0 {
            format!("+{exp}")
        } else {
            exp.to_string()
        };
        if k == 1 {
            format!("{digits}e{exp}")
        } else {
            format!("{}.{}e{exp}", &digits[..1], &digits[1..])
        }
    };
    format!("{sign}{body}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_as_js() {
        assert_eq!(js_number(1000.0), "1000");
        assert_eq!(js_number(1.5), "1.5");
        assert_eq!(js_number(1e21), "1e+21");
        assert_eq!(js_number(1e-7), "1e-7");
        assert_eq!(js_number(0.000001), "0.000001");
        assert_eq!(js_number(-2.5e-8), "-2.5e-8");
    }

    #[test]
    fn index_keys_come_first() {
        let mut e = Vec::new();
        for k in ["b", "2", "1", "a"] {
            set_key(&mut e, k.encode_utf16().collect(), Js::Null);
        }
        let keys: Vec<String> = e.iter().map(|(k, _)| String::from_utf16_lossy(k)).collect();
        assert_eq!(keys, ["1", "2", "b", "a"]);
    }
}
