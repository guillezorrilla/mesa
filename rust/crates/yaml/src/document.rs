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
            units: None,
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
    node_ref: &'n Node,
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
                node_ref: node,
                name: node.anchor.as_deref().unwrap_or(""),
                value: None,
                count: 1,
                alias_count: 0,
            });
        }
        let value = match &node.kind {
            // merge.js's tag is a key's default only: as a value `<<` is a string.
            Kind::Scalar(s) => match &s.value {
                Value::Null => Js::Null,
                Value::Bool(b) => Js::Bool(*b),
                Value::Num(n) => Js::Num(*n),
                Value::Str(u) => Js::Str(u.clone()),
                Value::Date(t) => Js::Date(*t),
                Value::Bytes(b) => Js::Buffer(b.clone()),
            },
            Kind::Seq(items) if node.tag.as_deref().is_some_and(|t| t == OMAP || t == PAIRS) => {
                self.ordered_pairs(node.tag.as_deref() == Some(OMAP), items)?
            }
            Kind::Map(pairs) if node.tag.as_deref() == Some(SET) && all_null(pairs) => {
                Js::Set(self.set_items(pairs)?.into_iter().map(|(k, _)| k).collect())
            }
            Kind::Seq(items) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.node(item)?);
                }
                Js::Arr(out)
            }
            Kind::Map(pairs) => self.object(
                pairs
                    .iter()
                    .map(|p| (Some(&p.key), p.value.as_ref()))
                    .collect(),
            )?,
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

    /// `YAMLMap.toJSON` into a plain object: addPairToJSMap for each pair, a `None` key the null
    /// scalar resolvePairs makes of an empty map.
    fn object(
        &mut self,
        pairs: Vec<(Option<&'n Node>, Option<&'n Node>)>,
    ) -> Result<Js, ToJsError> {
        let mut entries: Vec<(Vec<u16>, Js)> = Vec::new();
        for (key, value) in pairs {
            let Some(key) = key else {
                // stringifyKey(null) is ''.
                set_key(&mut entries, Vec::new(), Js::Null);
                continue;
            };
            if self.yaml11() && merge_key(key) {
                // addMergeToJSMap: each source's keys defined where the map lacks them.
                for source in self.merge_sources(value)? {
                    for ((k, _), v) in source {
                        let k = property_key(&k)?;
                        if !entries.iter().any(|(e, _)| *e == k) {
                            set_key(&mut entries, k, v);
                        }
                    }
                }
                continue;
            }
            let js_key = match &key.kind {
                // An alias inside its own anchor: the object being built, only written.
                Kind::Alias(source) if self.in_progress(key, source) => {
                    self.resolve_counted(key, source)?;
                    Js::Obj(Vec::new())
                }
                _ => self.node(key)?,
            };
            let k = match js_key {
                // addPairToJSMap's stringifyKey: a collection key is written as flow text.
                Js::Arr(_) | Js::Obj(_) => {
                    let names = self.anchors.iter().map(|a| a.name.to_string()).collect();
                    crate::stringify::key_string(self.dirs, key, names).map_err(|m| {
                        match m.strip_prefix("unsupported: ") {
                            Some(u) => ToJsError::Unsupported(u.into()),
                            None => ToJsError::Error(m),
                        }
                    })?
                }
                // String(date) is in the local time zone.
                Js::Date(_) | Js::Buffer(_) | Js::Map(_) | Js::Set(_) => {
                    return Err(ToJsError::Unsupported(
                        "a Date, Buffer, Map or Set as an object's key".into(),
                    ));
                }
                k => string_key(&k),
            };
            let v = match value {
                Some(v) => self.node(v)?,
                None => Js::Null,
            };
            set_key(&mut entries, k, v);
        }
        Ok(Js::Obj(entries))
    }

    /// pairs.js and omap.js: resolvePairs makes each item a pair (a map its first, an empty map
    /// a null key, anything else a key with a null value); !!pairs reads each as a one-key
    /// object, !!omap as a Map's entry, a repeated key thrown.
    fn ordered_pairs(&mut self, omap: bool, items: &'n [Node]) -> Result<Js, ToJsError> {
        let mut pairs: Vec<(Option<&'n Node>, Option<&'n Node>)> = Vec::new();
        for item in items {
            match &item.kind {
                Kind::Map(ps) => {
                    if item.anchor.is_some() {
                        // resolvePairs drops the map node, its anchor with it.
                        return Err(ToJsError::Unsupported("an anchor on a pair's map".into()));
                    }
                    pairs.push(
                        ps.first()
                            .map_or((None, None), |p| (Some(&p.key), p.value.as_ref())),
                    );
                }
                _ => pairs.push((Some(item), None)),
            }
        }
        if !omap {
            let mut out = Vec::new();
            for p in pairs {
                out.push(self.object(vec![p])?);
            }
            return Ok(Js::Arr(out));
        }
        let mut out: Vec<((Js, Id), Js)> = Vec::new();
        for (key, value) in pairs {
            let k = match key {
                Some(k) if self.yaml11() && merge_key(k) => {
                    // merge.js's Symbol as a Map key.
                    return Err(ToJsError::Unsupported(
                        "a merge key in an ordered map".into(),
                    ));
                }
                Some(k) => self.keyed(k)?,
                None => (Js::Null, Id::Fresh),
            };
            let v = match value {
                Some(v) => self.node(v)?,
                None => Js::Null,
            };
            if out.iter().any(|(e, _)| same(e, &k)) {
                return Err(ToJsError::Error(
                    "Ordered maps must not include duplicate keys".into(),
                ));
            }
            out.push((k, v));
        }
        Ok(Js::Map(out.into_iter().map(|((k, _), v)| (k, v)).collect()))
    }

    /// `node`'s value with its identity (`Id`).
    fn keyed(&mut self, node: &'n Node) -> Result<(Js, Id), ToJsError> {
        let v = self.node(node)?;
        let target = match &node.kind {
            Kind::Alias(source) => self.resolve(node, source),
            _ => Some(node),
        };
        let id = match target {
            Some(t) if matches!(v, Js::Date(_) | Js::Buffer(_)) => Id::Node(t),
            Some(t) if matches!(node.kind, Kind::Alias(_)) || t.anchor.is_some() => self
                .anchors
                .iter()
                .rposition(|a| std::ptr::eq(a.node, t))
                .map_or(Id::Fresh, Id::Entry),
            _ => Id::Fresh,
        };
        Ok((v, id))
    }

    /// Whether `alias` resolves to a collection still being built.
    fn in_progress(&self, alias: &'n Node, source: &str) -> bool {
        self.resolve(alias, source).is_some_and(|found| {
            self.anchors
                .iter()
                .rev()
                .find(|a| std::ptr::eq(a.node, found))
                .is_some_and(|a| a.value.is_none())
        })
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
    fn merge_sources(&mut self, value: Option<&'n Node>) -> Result<Vec<Entries>, ToJsError> {
        let value = match value {
            Some(v) => self.resolved(v)?,
            None => None,
        };
        let items: Vec<Option<&'n Node>> = match value {
            // An !!omap's or !!pairs' items are pairs, never maps.
            Some(Node {
                kind: Kind::Seq(items),
                tag: Some(t),
                ..
            }) if !items.is_empty() && (t == OMAP || t == PAIRS) => vec![None],
            Some(Node {
                kind: Kind::Seq(items),
                ..
            }) => {
                let mut out = Vec::new();
                for i in items {
                    out.push(self.resolved(i)?);
                }
                out
            }
            other => vec![other],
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
            if self.merging.len() > 1000 {
                // A map merged into itself ends at the alias count; this guards the stack.
                return Err(ToJsError::Unsupported("a merge nested past 1000".into()));
            }
            self.merging.push(source);
            let entries = if source.tag.as_deref() == Some(SET) && all_null(pairs) {
                // YAMLSet.toJSON gives a Set, whose items mergeValue destructures as entries.
                self.set_items(pairs)
                    .and_then(|items| items.into_iter().map(|(item, _)| set_entry(item)).collect())
            } else {
                self.map_entries(pairs)
            };
            self.merging.pop();
            sources.push(entries?);
        }
        Ok(sources)
    }

    /// `YAMLSet.toJSON`: addPairToJSMap into a Set, the keys alone with their identity.
    fn set_items(&mut self, pairs: &'n [crate::nodes::Pair]) -> Result<Vec<(Js, Id)>, ToJsError> {
        let mut out: Vec<(Js, Id)> = Vec::new();
        for p in pairs {
            let keys: Vec<(Js, Id)> = if self.yaml11() && merge_key(&p.key) {
                let sources = self.merge_sources(p.value.as_ref())?;
                sources.into_iter().flatten().map(|(k, _)| k).collect()
            } else {
                vec![self.keyed(&p.key)?]
            };
            for k in keys {
                if !out.iter().any(|e| same(e, &k)) {
                    out.push(k);
                }
            }
        }
        Ok(out)
    }

    /// merge.js `resolveAliasValue`: `node` with an alias resolved to its anchor and counted
    /// (none where none is set before it).
    fn resolved(&mut self, node: &'n Node) -> Result<Option<&'n Node>, ToJsError> {
        match &node.kind {
            Kind::Alias(source) => Ok(self
                .resolve_counted(node, source)?
                .map(|i| self.anchors[i].node_ref)),
            _ => Ok(Some(node)),
        }
    }

    /// `YAMLMap.toJSON(null, ctx, Map)`: the entries keyed by JS value (SameValueZero), a merge
    /// key's sources added where the map lacks their keys.
    fn map_entries(&mut self, pairs: &'n [crate::nodes::Pair]) -> Result<Entries, ToJsError> {
        let mut out: Vec<((Js, Id), Js)> = Vec::new();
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
            let key = self.keyed(&p.key)?;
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
        let Some(i) = self.resolve_counted(alias, source)? else {
            return Err(ToJsError::Reference(format!(
                "Unresolved alias (the anchor must be set before the alias): {source}"
            )));
        };
        match &self.anchors[i].value {
            Some(v) => Ok(v.clone()),
            // The collection being built: JS holds a cycle, which no JSON value does.
            None => Err(ToJsError::Unsupported(format!(
                "an alias inside its own anchor {}",
                self.anchors[i].name
            ))),
        }
    }

    /// `Alias.resolve(doc, ctx)`: the anchor's entry (its node read first where it was not),
    /// counted against yaml's `maxAliasCount` of 100; `None` where no anchor is set before it.
    fn resolve_counted(
        &mut self,
        alias: &'n Node,
        source: &str,
    ) -> Result<Option<usize>, ToJsError> {
        let Some(found) = self.resolve(alias, source) else {
            return Ok(None);
        };
        if !self.anchors.iter().any(|a| std::ptr::eq(a.node, found)) {
            self.node(found)?;
        }
        let i = self
            .anchors
            .iter()
            .rposition(|a| std::ptr::eq(a.node, found))
            .unwrap(); // INFALLIBLE: node(found) just above registered found as an anchor
        self.anchors[i].count += 1;
        if self.anchors[i].alias_count == 0 {
            self.anchors[i].alias_count = self.alias_count(found);
        }
        if self.anchors[i].count * self.anchors[i].alias_count > 100 {
            return Err(ToJsError::Reference(
                "Excessive alias count indicates a resource exhaustion attack".into(),
            ));
        }
        Ok(Some(i))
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

/// mergeValue's `const [key, value]` of a !!set item: a string's first two code points, an
/// array's or a Buffer's first two items, `undefined` past the end; V8's TypeError for an item
/// that is not iterable.
fn set_entry(item: Js) -> Result<((Js, Id), Js), ToJsError> {
    let two: Vec<Js> = match item {
        Js::Str(units) => char::decode_utf16(units.iter().copied())
            .scan(0, |at, c| {
                let n = c.map_or(1, char::len_utf16);
                let unit = units[*at..*at + n].to_vec();
                *at += n;
                Some(Js::Str(unit))
            })
            .take(2)
            .collect(),
        Js::Arr(items) => items.into_iter().take(2).collect(),
        Js::Buffer(bytes) => bytes
            .iter()
            .take(2)
            .map(|b| Js::Num(f64::from(*b)))
            .collect(),
        Js::Set(_) | Js::Map(_) => {
            // A !!set or !!omap as a set's key: iterable in JS, its items not tracked by identity.
            return Err(ToJsError::Unsupported(
                "a collection key in a !!set merge source".into(),
            ));
        }
        _ => return Err(ToJsError::Error(".for is not iterable".into())),
    };
    let mut two = two.into_iter();
    let key = two.next().unwrap_or(Js::Undefined);
    let value = two.next().unwrap_or(Js::Undefined);
    if matches!(
        key,
        Js::Arr(_) | Js::Obj(_) | Js::Map(_) | Js::Set(_) | Js::Date(_) | Js::Buffer(_)
    ) {
        // An object key's identity (a Map target dedups by it) is not tracked through an array.
        return Err(ToJsError::Unsupported(
            "an object key in a !!set merge source".into(),
        ));
    }
    Ok(((key, Id::Fresh), value))
}

/// The property key `Object.defineProperty` makes of a merged map's JS key (ToPropertyKey).
fn property_key(key: &Js) -> Result<Vec<u16>, ToJsError> {
    Ok(match key {
        Js::Null => "null".encode_utf16().collect(),
        Js::Arr(_) | Js::Obj(_) | Js::Map(_) | Js::Set(_) => js_string(key)?,
        Js::Date(_) | Js::Buffer(_) => {
            // String(date) is in the local time zone, String(buffer) its UTF-8 text.
            return Err(ToJsError::Unsupported(
                "a Date or Buffer key in a merge source".into(),
            ));
        }
        other => string_key(other),
    })
}

/// `String(value)` of a merged collection key: an array joined with commas (null as ''), an
/// object `[object Object]`.
fn js_string(v: &Js) -> Result<Vec<u16>, ToJsError> {
    Ok(match v {
        Js::Null | Js::Undefined => Vec::new(),
        Js::Arr(items) => {
            let mut out = Vec::new();
            for (n, item) in items.iter().enumerate() {
                if n > 0 {
                    out.push(u16::from(b','));
                }
                out.extend(js_string(item)?);
            }
            out
        }
        Js::Obj(_) => "[object Object]".encode_utf16().collect(),
        Js::Map(_) => "[object Map]".encode_utf16().collect(),
        Js::Set(_) => "[object Set]".encode_utf16().collect(),
        Js::Date(_) | Js::Buffer(_) => {
            return Err(ToJsError::Unsupported(
                "a Date or Buffer key in a merge source".into(),
            ));
        }
        other => string_key(other),
    })
}

/// Which JS object a value is: a Date or a Buffer is its scalar's own value, a collection an
/// anchor's `res` (each alias to it the same one); any other collection is new.
/// A Map's entries, each key with its identity.
type Entries = Vec<((Js, Id), Js)>;

#[derive(Clone, Copy, PartialEq)]
enum Id {
    Node(*const Node),
    Entry(usize),
    Fresh,
}

/// SameValueZero, as a Map or a Set finds a key: an object equals only itself.
fn same(a: &(Js, Id), b: &(Js, Id)) -> bool {
    match (&a.0, &b.0) {
        (Js::Num(x), Js::Num(y)) => x == y || (x.is_nan() && y.is_nan()),
        (Js::Str(x), Js::Str(y)) => x == y,
        (Js::Bool(x), Js::Bool(y)) => x == y,
        (Js::Null, Js::Null) | (Js::Undefined, Js::Undefined) => true,
        _ => a.1 != Id::Fresh && a.1 == b.1,
    }
}

/// set.js's test: a map whose values are all null, as `hasAllNullValues(true)` reads it.
fn all_null(pairs: &[crate::nodes::Pair]) -> bool {
    pairs.iter().all(|p| match &p.value {
        None => true,
        Some(v) => {
            matches!(&v.kind, Kind::Scalar(s) if s.value == Value::Null)
                && v.comment_before.is_none()
                && v.comment.is_none()
                && v.tag.is_none()
        }
    })
}

const SET: &str = "tag:yaml.org,2002:set";
const OMAP: &str = "tag:yaml.org,2002:omap";
const PAIRS: &str = "tag:yaml.org,2002:pairs";

/// `stringifyKey(key, jsKey)` for a key that is not a collection.
fn string_key(key: &Js) -> Vec<u16> {
    match key {
        Js::Undefined => "undefined".encode_utf16().collect(),
        Js::Null => Vec::new(),
        Js::Bool(b) => (if *b { "true" } else { "false" }).encode_utf16().collect(),
        Js::Num(n) => js_number(*n).encode_utf16().collect(),
        Js::Str(s) => s.clone(),
        // INFALLIBLE: the callers match objects first
        _ => unreachable!("an object key is written by key_string"),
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
