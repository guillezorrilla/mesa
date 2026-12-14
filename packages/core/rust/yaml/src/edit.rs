//! doc/createNode.ts and the path edits: Document's and Collection's setIn, deleteIn, hasIn and
//! getIn, over YAMLMap's and YAMLSeq's get, set, has and delete. Keys are strings, as core's
//! dotted paths give them.

#![forbid(unsafe_code)]

use crate::document::Document;
use crate::nodes::{Kind, Node, Pair, Value};
use crate::stringify::str_to_number;
use js_json::Js;

/// createNode(value) for a JSON value.
pub fn create_node(v: &Js) -> Node {
    match v {
        Js::Null => Node::scalar(Value::Null),
        Js::Bool(b) => Node::scalar(Value::Bool(*b)),
        Js::Num(n) => Node::scalar(Value::Num(*n)),
        Js::Str(s) => Node::scalar(Value::Str(s.clone())),
        Js::Arr(items) => Node::new(Kind::Seq(items.iter().map(create_node).collect())),
        Js::Obj(entries) => Node::new(Kind::Map(
            entries
                .iter()
                .map(|(k, v)| Pair {
                    key: Node::scalar(Value::Str(k.clone())),
                    value: Some(create_node(v)),
                })
                .collect(),
        )),
        // INFALLIBLE: callers build values from JSON and the bridge's JSON markers, which port.rs
        // declines for these.
        Js::Undefined | Js::Date(_) | Js::Buffer(_) | Js::Map(_) | Js::Set(_) => unreachable!(),
    }
}

/// The value as `setIn` keeps it: plain, not a node.
fn raw(v: &Js) -> Node {
    let mut n = create_node(v);
    n.raw = true;
    n
}

fn raw_key(key: &str) -> Node {
    raw(&Js::Str(key.encode_utf16().collect()))
}

/// isScalarValue
fn is_scalar_value(n: &Node) -> bool {
    n.raw && matches!(n.kind, Kind::Scalar(_))
}

/// collectionFromPath: `{k1: {k2: ... value}}` as nodes.
fn collection_from_path(path: &[&str], mut value: Node) -> Node {
    value.raw = false;
    for k in path.iter().rev() {
        value = Node::new(Kind::Map(vec![Pair {
            key: Node::scalar(Value::Str(k.encode_utf16().collect())),
            value: Some(value),
        }]));
    }
    value
}

/// asItemIndex
pub(crate) fn item_index(key: &str) -> Option<usize> {
    if key.is_empty() {
        return None;
    }
    let n = str_to_number(key);
    (n.is_finite() && n.fract() == 0.0 && (0.0..9_007_199_254_740_992.0).contains(&n))
        .then_some(n as usize)
}

/// findPair: the pair whose key is the scalar string `key`.
fn find_pair(pairs: &[Pair], key: &str) -> Option<usize> {
    let k: Vec<u16> = key.encode_utf16().collect();
    pairs
        .iter()
        .position(|p| matches!(&p.key.kind, Kind::Scalar(s) if s.value == Value::Str(k.clone())))
}

fn not_collection(key: &str, rest: &[&str]) -> String {
    format!(
        "Expected YAML collection at {key}. Remaining path: {}",
        rest.join(",")
    )
}

impl Node {
    /// `get(key, true)`; `None` is undefined.
    fn get(&self, key: &str) -> Option<&Node> {
        match &self.kind {
            Kind::Map(pairs) => {
                let v = pairs[find_pair(pairs, key)?].value.as_ref()?;
                // `?? undefined`: a plain null is undefined too.
                (!(v.raw && matches!(&v.kind, Kind::Scalar(s) if s.value == Value::Null)))
                    .then_some(v)
            }
            Kind::Seq(items) => items.get(item_index(key)?).filter(|n| !n.hole),
            _ => None,
        }
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut Node> {
        self.get(key)?;
        match &mut self.kind {
            Kind::Map(pairs) => {
                let i = find_pair(pairs, key)?;
                pairs[i].value.as_mut()
            }
            Kind::Seq(items) => items.get_mut(item_index(key)?),
            _ => None,
        }
    }

    fn has(&self, key: &str) -> bool {
        match &self.kind {
            Kind::Map(pairs) => find_pair(pairs, key).is_some(),
            Kind::Seq(items) => item_index(key).is_some_and(|i| i < items.len()),
            _ => false,
        }
    }

    fn delete(&mut self, key: &str) -> bool {
        match &mut self.kind {
            Kind::Map(pairs) => find_pair(pairs, key).map(|i| pairs.remove(i)).is_some(),
            Kind::Seq(items) => match item_index(key) {
                Some(i) if i < items.len() => {
                    items.remove(i);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// `set(key, value)`: a scalar keeps its node (style, comments) and takes the new value.
    fn set(&mut self, key: &str, value: Node) -> Result<(), String> {
        let slot = match &mut self.kind {
            Kind::Map(pairs) => match find_pair(pairs, key) {
                Some(i) => &mut pairs[i].value,
                None => {
                    pairs.push(Pair {
                        key: raw_key(key),
                        value: Some(value),
                    });
                    return Ok(());
                }
            },
            Kind::Seq(items) => {
                let Some(i) = item_index(key) else {
                    return Err(format!("Expected a valid index, not {key}."));
                };
                if i == items.len() {
                    items.push(value);
                    return Ok(());
                }
                if i > items.len() {
                    let mut hole = Node::scalar(Value::Null);
                    hole.raw = true;
                    hole.hole = true;
                    items.resize(i, hole);
                    items.push(value);
                    return Ok(());
                }
                let prev = &mut items[i];
                if prev.is_scalar_node() && is_scalar_value(&value) {
                    set_value(prev, value);
                } else {
                    *prev = value;
                }
                return Ok(());
            }
            _ => return Err("not a collection".into()),
        };
        match slot {
            Some(prev) if prev.is_scalar_node() && is_scalar_value(&value) => {
                set_value(prev, value)
            }
            _ => *slot = Some(value),
        }
        Ok(())
    }

    /// Collection.setIn
    fn set_in(&mut self, path: &[&str], value: Node) -> Result<(), String> {
        let (key, rest) = path.split_first().ok_or("an empty path")?;
        if rest.is_empty() {
            return self.set(key, value);
        }
        match self.get(key) {
            Some(n) if n.is_collection_node() => self.get_mut(key).unwrap().set_in(rest, value), // INFALLIBLE: get just found this key
            None => self.set(key, collection_from_path(rest, value)),
            Some(_) => Err(not_collection(key, rest)),
        }
    }

    /// Collection.deleteIn
    fn delete_in(&mut self, path: &[&str]) -> Result<bool, String> {
        let (key, rest) = path.split_first().ok_or("an empty path")?;
        if rest.is_empty() {
            return Ok(self.delete(key));
        }
        match self.get_mut(key) {
            Some(n) if n.is_collection_node() => n.delete_in(rest),
            _ => Err(not_collection(key, rest)),
        }
    }

    fn has_in(&self, path: &[&str]) -> bool {
        let Some((key, rest)) = path.split_first() else {
            return false;
        };
        if rest.is_empty() {
            return self.has(key);
        }
        self.get(key)
            .is_some_and(|n| n.is_collection_node() && n.has_in(rest))
    }

    fn get_in(&self, path: &[&str]) -> Option<&Node> {
        let (key, rest) = path.split_first()?;
        let node = self.get(key)?;
        if rest.is_empty() {
            return Some(node);
        }
        node.is_collection_node()
            .then(|| node.get_in(rest))
            .flatten()
    }

    fn get_in_mut(&mut self, path: &[&str]) -> Option<&mut Node> {
        let (key, rest) = path.split_first()?;
        let node = self.get_mut(key)?;
        if rest.is_empty() {
            return Some(node);
        }
        if node.is_collection_node() {
            node.get_in_mut(rest)
        } else {
            None
        }
    }
}

fn set_value(prev: &mut Node, value: Node) {
    if let (Kind::Scalar(p), Kind::Scalar(v)) = (&mut prev.kind, value.kind) {
        p.value = v.value;
    }
}

const NOT_A_COLLECTION: &str = "Expected a YAML collection as document contents";

impl Document {
    /// A document of `value`, as `new Document(value)` makes it.
    pub fn from_value(value: &Js) -> Document {
        let mut doc = Document::new(Default::default());
        doc.contents = Some(create_node(value));
        doc
    }

    /// `doc.setIn(path, value)`.
    pub fn set_in(&mut self, path: &[&str], value: &Js) -> Result<(), String> {
        if path.is_empty() {
            self.contents = Some(raw(value));
            return Ok(());
        }
        match &mut self.contents {
            None => {
                self.contents = Some(collection_from_path(path, create_node(value)));
                Ok(())
            }
            Some(c) if c.is_collection_node() => c.set_in(path, raw(value)),
            Some(_) => Err(NOT_A_COLLECTION.into()),
        }
    }

    /// `doc.deleteIn(path)`.
    pub fn delete_in(&mut self, path: &[&str]) -> Result<bool, String> {
        if path.is_empty() {
            return Ok(self.contents.take().is_some());
        }
        match &mut self.contents {
            Some(c) if c.is_collection_node() => c.delete_in(path),
            _ => Err(NOT_A_COLLECTION.into()),
        }
    }

    /// `doc.hasIn(path)`.
    pub fn has_in(&self, path: &[&str]) -> bool {
        match &self.contents {
            _ if path.is_empty() => true,
            Some(c) if c.is_collection_node() => c.has_in(path),
            _ => false,
        }
    }

    /// `doc.getIn(path, true)`.
    pub fn get_in(&self, path: &[&str]) -> Option<&Node> {
        let c = self.contents.as_ref()?;
        if path.is_empty() {
            return Some(c);
        }
        c.is_collection_node().then(|| c.get_in(path)).flatten()
    }

    /// `doc.getIn(path, true)`, to change the node.
    pub fn get_in_mut(&mut self, path: &[&str]) -> Option<&mut Node> {
        let c = self.contents.as_mut()?;
        if path.is_empty() {
            return Some(c);
        }
        if c.is_collection_node() {
            c.get_in_mut(path)
        } else {
            None
        }
    }

    /// `doc.toString()`.
    pub fn to_string(&self) -> Result<String, String> {
        String::from_utf16(&self.to_units()?).map_err(|_| "a lone surrogate in the text".into())
    }

    /// `doc.toString()` as UTF-16 units, where a fold can leave half a surrogate pair.
    pub fn to_units(&self) -> Result<Vec<u16>, String> {
        if !self.errors.is_empty() {
            return Err("Document with errors cannot be stringified".into());
        }
        if let Some(u) = &self.unsupported {
            return Err(format!("unsupported: {u}"));
        }
        if self.yaml11 {
            return Err("unsupported: the text of a YAML 1.1 document".into());
        }
        crate::stringify::stringify_units(self)
    }
}

/// `stringify(value)`.
pub fn stringify(value: &Js) -> Result<String, String> {
    Document::from_value(value).to_string()
}

/// yaml-text.ts `yamlText` (writeYaml's text): `data` as YAML under an optional header comment.
pub fn write_text(data: &Js, header: Option<&str>) -> Result<String, String> {
    String::from_utf16(&write_units(data, header)?)
        .map_err(|_| "a lone surrogate in the text".into())
}

/// `write_text` as UTF-16 units. A fold of a double-quoted line can cut a surrogate pair, which
/// stringify leaves as two raw halves and parseDocument joins again over the escaped break; the
/// parser reads Rust text, so each half stands in as a private-use character the text lacks
/// (one unit wide, printable, as the half is) and goes back after.
pub fn write_units(data: &Js, header: Option<&str>) -> Result<Vec<u16>, String> {
    let units = Document::from_value(data).to_units()?;
    let mut stand: Vec<(u16, u16)> = Vec::new();
    let text: Vec<u16> = {
        let mut unused = (0xe000u16..0xf900).filter(|c| !units.contains(c));
        let mut out = units.clone();
        let mut i = 0;
        while i < out.len() {
            let pair = (0xd800..0xdc00).contains(&out[i])
                && out.get(i + 1).is_some_and(|d| (0xdc00..0xe000).contains(d));
            if pair {
                i += 2;
                continue;
            }
            if (0xd800..0xe000).contains(&out[i]) {
                let half = out[i];
                out[i] = match stand.iter().find(|(h, _)| *h == half) {
                    Some(&(_, s)) => s,
                    None => {
                        let s = unused.next().ok_or("no private-use character left")?;
                        stand.push((half, s));
                        s
                    }
                };
            }
            i += 1;
        }
        out
    };
    let text = String::from_utf16(&text).map_err(|e| e.to_string())?;
    let mut doc = crate::parse_document(&text);
    if let Some(h) = header.filter(|h| !h.is_empty()) {
        doc.comment_before = Some(format!(" {h}"));
    }
    let mut out = doc.to_units()?;
    for u in &mut out {
        if let Some(&(half, _)) = stand.iter().find(|(_, s)| s == u) {
            *u = half;
        }
    }
    Ok(out)
}

impl Document {
    /// yaml-text.ts `setYamlText`'s edit: `keys` set to `value` with its parent map written as a
    /// block (a map written `{}` would stay a flow map as it gains entries), or with no value the
    /// key removed along with each map that leaves empty, so no `worktrees: {}` stays behind.
    pub fn set_path(&mut self, keys: &[&str], value: Option<&Js>) -> Result<(), String> {
        if self.yaml11 {
            return Err("unsupported: an edit of a YAML 1.1 document".into());
        }
        let Some(value) = value else {
            if self.has_in(keys) {
                self.delete_in(keys)?;
            }
            for depth in (1..keys.len()).rev() {
                let empty = matches!(
                    self.get_in(&keys[..depth]),
                    Some(n) if !n.raw && matches!(&n.kind, Kind::Map(m) if m.is_empty())
                );
                if !empty {
                    break;
                }
                self.delete_in(&keys[..depth])?;
            }
            return Ok(());
        };
        self.set_in(keys, value)?;
        if let Some(parent) = self.get_in_mut(&keys[..keys.len().saturating_sub(1)])
            && !parent.raw
            && matches!(parent.kind, Kind::Map(_))
        {
            parent.flow = Some(false);
        }
        Ok(())
    }
}
