//! stringify/: a document back to text, as `doc.toString()` writes it with the default options:
//! stringifyDocument, stringify (with stringifyProps and getTagObject), stringifyCollection,
//! stringifyPair, stringifyString, foldFlowLines, stringifyComment, stringifyNumber, and the core
//! schema's own stringify functions. Text is UTF-16, as yaml measures it.

#![forbid(unsafe_code)]

use crate::directives::{Directives, is_js_space};
use crate::document::{Document, js_number};
use crate::nodes::{Format, Kind, Node, Pair, Scalar, ScalarType, U16, Value};

type S = U16;

const LINE_WIDTH: i64 = 80;
const MIN_CONTENT_WIDTH: i64 = 20;
const MULTILINE_DOUBLE_MIN: usize = 40;
const NL: u16 = 10;
const CR: u16 = 13;
const SP: u16 = 32;
const TAB: u16 = 9;

fn u(s: &str) -> S {
    s.encode_utf16().collect()
}

const fn c(ch: char) -> u16 {
    ch as u16
}

fn cat(parts: &[&[u16]]) -> S {
    parts.concat()
}

fn has(s: &[u16], ch: u16) -> bool {
    s.contains(&ch)
}

fn step(indent: &[u16]) -> S {
    cat(&[indent, &u("  ")])
}

/// A comment, if yaml would print it (a non-empty string).
fn some(text: &Option<String>) -> Option<S> {
    text.as_deref().filter(|t| !t.is_empty()).map(u)
}

fn is_line_end(ch: u16) -> bool {
    matches!(ch, 0x0a | 0x0d | 0x2028 | 0x2029)
}

fn is_space(ch: u16) -> bool {
    char::from_u32(u32::from(ch)).is_some_and(is_js_space)
}

/// The start of each line, as a regex with the `m` flag sees them.
fn line_starts(s: &[u16]) -> Vec<usize> {
    let mut out = vec![0];
    out.extend((0..s.len()).filter(|&i| is_line_end(s[i])).map(|i| i + 1));
    out
}

/// `/^(%|---|\.\.\.)/m`
fn has_document_marker(s: &[u16]) -> bool {
    line_starts(s).into_iter().any(|i| {
        s.get(i) == Some(&c('%')) || s[i..].starts_with(&u("---")) || s[i..].starts_with(&u("..."))
    })
}

/// `s.replace(/\n+/g, '$&' + after)`
fn after_newlines(s: &[u16], after: &[u16]) -> S {
    let mut out = S::new();
    for (i, &ch) in s.iter().enumerate() {
        out.push(ch);
        if ch == NL && s.get(i + 1) != Some(&NL) {
            out.extend_from_slice(after);
        }
    }
    out
}

/// `s.replace(/\n+/g, '\n$&')`
fn before_newlines(s: &[u16]) -> S {
    let mut out = S::new();
    for (i, &ch) in s.iter().enumerate() {
        if ch == NL && (i == 0 || s[i - 1] != NL) {
            out.push(NL);
        }
        out.push(ch);
    }
    out
}

/// `JSON.stringify(s)`, lone surrogates escaped.
pub(crate) fn json_quote(s: &[u16]) -> S {
    let mut out = vec![c('"')];
    let mut i = 0;
    while i < s.len() {
        let ch = s[i];
        match ch {
            0x22 => out.extend(u("\\\"")),
            0x5c => out.extend(u("\\\\")),
            8 => out.extend(u("\\b")),
            9 => out.extend(u("\\t")),
            10 => out.extend(u("\\n")),
            12 => out.extend(u("\\f")),
            13 => out.extend(u("\\r")),
            0..=0x1f => out.extend(u(&format!("\\u{ch:04x}"))),
            0xd800..=0xdbff if matches!(s.get(i + 1), Some(0xdc00..=0xdfff)) => {
                out.extend_from_slice(&s[i..i + 2]);
                i += 1;
            }
            0xd800..=0xdfff => out.extend(u(&format!("\\u{ch:04x}"))),
            _ => out.push(ch),
        }
        i += 1;
    }
    out.push(c('"'));
    out
}

fn has_lone_surrogate(s: &[u16]) -> bool {
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            0xd800..=0xdbff if matches!(s.get(i + 1), Some(0xdc00..=0xdfff)) => i += 1,
            0xd800..=0xdfff => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

/// stringifyComment: `/^(?!$)(?: $)?/gm` to `#`.
fn comment_string(s: &[u16]) -> S {
    let starts = line_starts(s);
    let mut out = S::new();
    let mut prev = 0;
    for &st in &starts {
        out.extend_from_slice(&s[prev..st]);
        prev = st;
        let at_end = |i: usize| i >= s.len() || is_line_end(s[i]);
        if at_end(st) {
            continue;
        }
        out.push(c('#'));
        if s[st] == SP && at_end(st + 1) {
            prev = st + 1;
        }
    }
    out.extend_from_slice(&s[prev..]);
    out
}

/// indentComment
fn indent_comment(comment: &[u16], indent: &[u16]) -> S {
    if !comment.is_empty() && comment.iter().all(|&ch| ch == NL) {
        return comment[1..].to_vec();
    }
    if indent.is_empty() {
        return comment.to_vec();
    }
    // /^(?! *$)/gm
    let starts = line_starts(comment);
    let mut out = S::new();
    let mut prev = 0;
    for &st in &starts {
        out.extend_from_slice(&comment[prev..st]);
        prev = st;
        let mut i = st;
        while i < comment.len() && comment[i] == SP {
            i += 1;
        }
        if !(i >= comment.len() || is_line_end(comment[i])) {
            out.extend_from_slice(indent);
        }
    }
    out.extend_from_slice(&comment[prev..]);
    out
}

/// lineComment
fn line_comment(s: &[u16], indent: &[u16], comment: &[u16]) -> S {
    if s.last() == Some(&NL) {
        indent_comment(comment, indent)
    } else if has(comment, NL) {
        cat(&[&[NL], &indent_comment(comment, indent)])
    } else if s.last() == Some(&SP) {
        comment.to_vec()
    } else {
        cat(&[&[SP], comment])
    }
}

/// The stringify context, as stringify.ts passes and copies it.
#[derive(Clone, Default)]
struct Ctx {
    indent: S,
    in_flow: Option<bool>,
    implicit_key: bool,
    indent_at_start: Option<i64>,
    all_null_values: bool,
    force_block_indent: bool,
    actual_string: bool,
}

impl Ctx {
    fn in_flow(&self) -> bool {
        self.in_flow == Some(true)
    }
}

/// What the onComment and onChompKeep callbacks would have been told.
#[derive(Clone, Copy, Default)]
struct Done {
    comment: bool,
    chomp_keep: bool,
}

/// The core schema's tags, in its order: getTagObject's candidates.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TagObj {
    Map,
    Seq,
    Str,
    Null,
    Bool,
    IntOct,
    Int,
    IntHex,
    FloatNaN,
    FloatExp,
    Float,
}

const TAGS: [TagObj; 11] = [
    TagObj::Map,
    TagObj::Seq,
    TagObj::Str,
    TagObj::Null,
    TagObj::Bool,
    TagObj::IntOct,
    TagObj::Int,
    TagObj::IntHex,
    TagObj::FloatNaN,
    TagObj::FloatExp,
    TagObj::Float,
];

impl TagObj {
    fn tag(self) -> &'static str {
        match self {
            TagObj::Map => "tag:yaml.org,2002:map",
            TagObj::Seq => "tag:yaml.org,2002:seq",
            TagObj::Str => "tag:yaml.org,2002:str",
            TagObj::Null => "tag:yaml.org,2002:null",
            TagObj::Bool => "tag:yaml.org,2002:bool",
            TagObj::IntOct | TagObj::Int | TagObj::IntHex => "tag:yaml.org,2002:int",
            TagObj::FloatNaN | TagObj::FloatExp | TagObj::Float => "tag:yaml.org,2002:float",
        }
    }

    fn format(self) -> Option<Format> {
        match self {
            TagObj::IntOct => Some(Format::Oct),
            TagObj::IntHex => Some(Format::Hex),
            TagObj::FloatExp => Some(Format::Exp),
            _ => None,
        }
    }

    fn identify(self, v: &Value) -> bool {
        let int = |n: f64| n.is_finite() && n.fract() == 0.0;
        match (self, v) {
            (TagObj::Str, Value::Str(_)) | (TagObj::Null, Value::Null) => true,
            (TagObj::Bool, Value::Bool(_)) => true,
            (TagObj::IntOct | TagObj::IntHex, Value::Num(n)) => int(*n) && *n >= 0.0,
            (TagObj::Int, Value::Num(n)) => int(*n),
            (TagObj::FloatNaN | TagObj::FloatExp | TagObj::Float, Value::Num(_)) => true,
            _ => false,
        }
    }

    fn has_test(self) -> bool {
        !matches!(self, TagObj::Map | TagObj::Seq | TagObj::Str)
    }
}

/// getTagObject
fn tag_object(node: &Node) -> Result<TagObj, String> {
    // yaml may have added these yaml-1.1 tags to the schema as it composed: not ported.
    if let Some(t) = node
        .tag
        .as_deref()
        .and_then(|t| t.strip_prefix("tag:yaml.org,2002:"))
        && ["binary", "omap", "pairs", "set", "timestamp"].contains(&t)
    {
        return Err(format!("unsupported: the tag:yaml.org,2002:{t} tag"));
    }
    let format = match &node.kind {
        Kind::Scalar(s) => s.format,
        _ => None,
    };
    if let Some(tag) = node.tag.as_deref().filter(|t| !t.is_empty()) {
        let found: Vec<TagObj> = TAGS.into_iter().filter(|t| t.tag() == tag).collect();
        if let Some(&first) = found.first() {
            return Ok(found
                .into_iter()
                .find(|t| t.format() == format)
                .unwrap_or(first));
        }
    }
    match &node.kind {
        Kind::Scalar(s) => {
            let mut found: Vec<TagObj> =
                TAGS.into_iter().filter(|t| t.identify(&s.value)).collect();
            if found.len() > 1 {
                let tested: Vec<TagObj> = found.iter().copied().filter(|t| t.has_test()).collect();
                if !tested.is_empty() {
                    found = tested;
                }
            }
            found
                .iter()
                .copied()
                .find(|t| t.format() == s.format)
                .or_else(|| found.iter().copied().find(|t| t.format().is_none()))
                .ok_or_else(|| "Tag not resolved for value".to_string())
        }
        Kind::Map(_) => Ok(TagObj::Map),
        Kind::Seq(_) => Ok(TagObj::Seq),
        Kind::Alias(_) => Err("Tag not resolved for Alias value".into()),
    }
}

/// anchorIsValid
fn anchor_is_valid(anchor: &str) -> Result<(), String> {
    let bad = anchor
        .chars()
        .any(|ch| (ch as u32) <= 0x19 || is_js_space(ch) || ",[]{}".contains(ch));
    if bad {
        let sa = String::from_utf16_lossy(&json_quote(&u(anchor)));
        return Err(format!(
            "Anchor must not contain whitespace or control characters: {sa}"
        ));
    }
    Ok(())
}

/// Directives.tagString
fn tag_string(dirs: &Directives, tag: &str) -> String {
    for (handle, prefix) in &dirs.tags {
        if let Some(rest) = tag.strip_prefix(prefix.as_str()) {
            let mut out = handle.clone();
            for ch in rest.chars() {
                match ch {
                    '!' => out.push_str("%21"),
                    ',' => out.push_str("%2C"),
                    '[' => out.push_str("%5B"),
                    ']' => out.push_str("%5D"),
                    '{' => out.push_str("%7B"),
                    '}' => out.push_str("%7D"),
                    _ => out.push(ch),
                }
            }
            return out;
        }
    }
    if tag.starts_with('!') {
        tag.into()
    } else {
        format!("!<{tag}>")
    }
}

fn collect_tags<'n>(node: &'n Node, out: &mut Vec<&'n str>) {
    if !node.raw
        && let Some(t) = node.tag.as_deref().filter(|t| !t.is_empty())
    {
        out.push(t);
    }
    match &node.kind {
        Kind::Map(pairs) => {
            for p in pairs {
                collect_tags(&p.key, out);
                if let Some(v) = &p.value {
                    collect_tags(v, out);
                }
            }
        }
        Kind::Seq(items) => items.iter().for_each(|n| collect_tags(n, out)),
        _ => {}
    }
}

/// Directives.toString(doc)
fn directives_string(dirs: &Directives, contents: Option<&Node>) -> S {
    let mut lines: Vec<String> = Vec::new();
    if dirs.explicit {
        let v = if dirs.version.is_empty() {
            "1.2"
        } else {
            dirs.version.as_str()
        };
        lines.push(format!("%YAML {v}"));
    }
    let mut names = Vec::new();
    if let Some(c) = contents {
        collect_tags(c, &mut names);
    }
    for (handle, prefix) in &dirs.tags {
        if handle == "!!" && prefix == "tag:yaml.org,2002:" {
            continue;
        }
        if names.iter().any(|n| n.starts_with(prefix.as_str())) {
            lines.push(format!("%TAG {handle} {prefix}"));
        }
    }
    u(&lines.join("\n"))
}

/// stringifyDocument(doc, {})
/// addPairToJSMap's stringifyKey for a collection key: `key.toString(strCtx)` in flow, with the
/// anchors toJS has met. toString writes the key without its own anchor and tag.
pub(crate) fn key_string(dirs: &Directives, key: &Node, anchors: Vec<String>) -> Result<S, String> {
    let mut w = Writer { dirs, anchors };
    let mut bare = key.clone();
    bare.anchor = None;
    bare.tag = None;
    let mut ctx = Ctx {
        in_flow: Some(true),
        ..Ctx::default()
    };
    Ok(w.stringify(&bare, &mut ctx)?.0)
}

/// `doc.toString()` as the UTF-16 units JS holds, a lone surrogate (half a pair a fold cut) kept.
pub fn stringify_units(doc: &Document) -> Result<Vec<u16>, String> {
    let mut lines: Vec<S> = Vec::new();
    let mut has_directives = false;
    let dir = directives_string(&doc.directives, doc.contents.as_ref());
    if !dir.is_empty() {
        lines.push(dir);
        has_directives = true;
    } else if doc.directives.doc_start == Some(true) {
        has_directives = true;
    }
    if has_directives {
        lines.push(u("---"));
    }
    let mut w = Writer {
        dirs: &doc.directives,
        anchors: Vec::new(),
    };
    let mut ctx = Ctx::default();
    if let Some(cb) = some(&doc.comment_before) {
        if lines.len() != 1 {
            lines.insert(0, S::new());
        }
        lines.insert(0, indent_comment(&comment_string(&cb), &[]));
    }
    let mut chomp_keep = false;
    let mut content_comment: Option<S> = None;
    match &doc.contents {
        Some(contents) => {
            if !contents.raw {
                if contents.space_before && has_directives {
                    lines.push(S::new());
                }
                if let Some(cb) = some(&contents.comment_before) {
                    lines.push(indent_comment(&comment_string(&cb), &[]));
                }
                ctx.force_block_indent = some(&doc.comment).is_some();
                content_comment = some(&contents.comment);
            }
            let keep_heard = content_comment.is_none();
            let (mut body, done) = w.stringify(contents, &mut ctx)?;
            if done.comment {
                content_comment = None;
            }
            if keep_heard && done.chomp_keep {
                chomp_keep = true;
            }
            if let Some(cc) = &content_comment {
                let lc = line_comment(&body, &[], &comment_string(cc));
                body.extend(lc);
            }
            let block = matches!(body.first(), Some(&ch) if ch == c('|') || ch == c('>'));
            if block && lines.last().is_some_and(|l| *l == u("---")) {
                let last = lines.last_mut().unwrap(); // INFALLIBLE: is_some_and just checked it
                *last = cat(&[&u("--- "), &body]);
            } else {
                lines.push(body);
            }
        }
        None => lines.push(u("null")),
    }
    if doc.directives.doc_end {
        if let Some(dc) = some(&doc.comment) {
            let cs = comment_string(&dc);
            if has(&cs, NL) {
                lines.push(u("..."));
                lines.push(indent_comment(&cs, &[]));
            } else {
                lines.push(cat(&[&u("... "), &cs]));
            }
        } else {
            lines.push(u("..."));
        }
    } else {
        let mut dc = some(&doc.comment);
        if chomp_keep && let Some(d) = &dc {
            let start = d.iter().take_while(|&&ch| ch == NL).count();
            dc = Some(d[start..].to_vec()).filter(|d| !d.is_empty());
        }
        if let Some(d) = dc {
            if (!chomp_keep || content_comment.is_some())
                && lines.last().is_none_or(|l| !l.is_empty())
            {
                lines.push(S::new());
            }
            lines.push(indent_comment(&comment_string(&d), &[]));
        }
    }
    let mut out = lines.join(&NL);
    out.push(NL);
    Ok(out)
}

enum Item<'a> {
    Node(&'a Node),
    Pair(&'a Pair),
}

fn value_is_null(p: &Pair) -> bool {
    p.value.as_ref().is_none_or(|v| {
        v.raw
            && matches!(
                v.kind,
                Kind::Scalar(Scalar {
                    value: Value::Null,
                    ..
                })
            )
    })
}

/// `!value` for a plain JS value.
fn raw_falsy(n: &Node) -> bool {
    match &n.kind {
        Kind::Scalar(s) => match &s.value {
            Value::Null => true,
            Value::Bool(b) => !b,
            Value::Num(x) => *x == 0.0 || x.is_nan(),
            Value::Str(t) => t.is_empty(),
            Value::Date(_) | Value::Bytes(_) => false,
        },
        _ => false,
    }
}

struct Writer<'d> {
    dirs: &'d Directives,
    anchors: Vec<String>,
}

impl Writer<'_> {
    /// stringify(item, ctx, onComment, onChompKeep) for a node; `ctx` takes its changes.
    fn stringify(&mut self, node: &Node, ctx: &mut Ctx) -> Result<(S, Done), String> {
        if let Kind::Alias(source) = &node.kind {
            anchor_is_valid(source)?;
            if !self.anchors.iter().any(|a| a == source) {
                return Err(format!(
                    "Unresolved alias (the anchor must be set before the alias): {source}"
                ));
            }
            let mut s = cat(&[&[c('*')], &u(source)]);
            if ctx.implicit_key {
                s.push(SP);
            }
            return Ok((s, Done::default()));
        }
        let tag_obj = tag_object(node)?;
        let props = self.props(node)?;
        if !props.is_empty() {
            ctx.indent_at_start = Some(ctx.indent_at_start.unwrap_or(0) + props.len() as i64 + 1);
        }
        let (s, done) = match (&node.kind, tag_obj) {
            // A scalar's tag on a collection: that tag's stringify gets the collection, whose
            // `value` is undefined (String: "undefined", Number: NaN, falsy).
            (Kind::Map(_) | Kind::Seq(_), t) if !matches!(t, TagObj::Map | TagObj::Seq) => {
                let value = match t {
                    TagObj::Str => Value::Str(u("undefined")),
                    TagObj::Null | TagObj::Bool => Value::Null,
                    _ => Value::Num(f64::NAN),
                };
                let s = Scalar::new(value);
                if t == TagObj::Str {
                    let mut sctx = ctx.clone();
                    sctx.actual_string = true;
                    string(&s, some(&node.comment), &mut sctx)
                } else {
                    (scalar_tag(t, &s, node.tag.as_deref())?, Done::default())
                }
            }
            (Kind::Map(pairs), _) => {
                let mut mctx = ctx.clone();
                if !ctx.all_null_values && pairs.iter().all(value_is_null) {
                    mctx.all_null_values = true;
                }
                let items: Vec<Item> = pairs.iter().map(Item::Pair).collect();
                let indent = ctx.indent.clone();
                self.collection(node, &items, &mctx, &u(""), ('{', '}'), indent)?
            }
            (Kind::Seq(nodes), _) => {
                let items: Vec<Item> = nodes.iter().map(Item::Node).collect();
                let indent = step(&ctx.indent);
                self.collection(node, &items, ctx, &u("- "), ('[', ']'), indent)?
            }
            (Kind::Scalar(s), TagObj::Str) => {
                let mut sctx = ctx.clone();
                sctx.actual_string = true;
                string(s, some(&node.comment), &mut sctx)
            }
            // A collection's tag on a scalar has no stringify: stringifyString takes ctx itself.
            (Kind::Scalar(s), TagObj::Map | TagObj::Seq) => string(s, some(&node.comment), ctx),
            (Kind::Scalar(s), t) => (scalar_tag(t, s, node.tag.as_deref())?, Done::default()),
            (Kind::Alias(_), _) => unreachable!(), // INFALLIBLE: an alias returns at the top of stringify
        };
        if props.is_empty() {
            return Ok((s, done));
        }
        let inline = matches!(node.kind, Kind::Scalar(_))
            || matches!(s.first(), Some(&ch) if ch == c('{') || ch == c('['));
        let out = if inline {
            cat(&[&props, &[SP], &s])
        } else {
            cat(&[&props, &[NL], &ctx.indent, &s])
        };
        Ok((out, done))
    }

    /// stringifyProps
    fn props(&mut self, node: &Node) -> Result<S, String> {
        let mut parts: Vec<String> = Vec::new();
        if let Some(anchor) = node.anchor.as_deref().filter(|a| !a.is_empty()) {
            anchor_is_valid(anchor)?;
            self.anchors.push(anchor.into());
            parts.push(format!("&{anchor}"));
        }
        if let Some(tag) = node.tag.as_deref().filter(|t| !t.is_empty()) {
            parts.push(tag_string(self.dirs, tag));
        }
        Ok(u(&parts.join(" ")))
    }

    fn item(&mut self, item: &Item, ctx: &mut Ctx) -> Result<(S, Done), String> {
        match item {
            Item::Node(n) => self.stringify(n, ctx),
            Item::Pair(p) => self.pair(p, ctx),
        }
    }

    /// stringifyCollection
    fn collection(
        &mut self,
        node: &Node,
        items: &[Item],
        ctx: &Ctx,
        prefix: &[u16],
        chars: (char, char),
        item_indent: S,
    ) -> Result<(S, Done), String> {
        if ctx.in_flow.or(node.flow).unwrap_or(false) {
            let s = self.flow_collection(items, ctx, chars, item_indent)?;
            return Ok((s, Done::default()));
        }
        let indent = ctx.indent.clone();
        let mut item_ctx = ctx.clone();
        item_ctx.indent = item_indent.clone();
        let mut chomp_keep = false;
        let mut lines: Vec<S> = Vec::new();
        for item in items {
            let mut comment = None;
            match item {
                Item::Node(n) if !n.raw => {
                    if !chomp_keep && n.space_before {
                        lines.push(S::new());
                    }
                    add_comment_before(&indent, &mut lines, &n.comment_before, chomp_keep);
                    comment = some(&n.comment);
                }
                Item::Pair(p) if !p.key.raw => {
                    if !chomp_keep && p.key.space_before {
                        lines.push(S::new());
                    }
                    add_comment_before(&indent, &mut lines, &p.key.comment_before, chomp_keep);
                }
                _ => {}
            }
            let (mut s, done) = self.item(item, &mut item_ctx)?;
            chomp_keep = done.chomp_keep;
            if done.comment {
                comment = None;
            }
            if let Some(cm) = &comment {
                let lc = line_comment(&s, &item_indent, &comment_string(cm));
                s.extend(lc);
            }
            if chomp_keep && comment.is_some() {
                chomp_keep = false;
            }
            lines.push(cat(&[prefix, &s]));
        }
        let mut s = if lines.is_empty() {
            vec![c(chars.0), c(chars.1)]
        } else {
            let mut s = lines[0].clone();
            for line in &lines[1..] {
                if line.is_empty() {
                    s.push(NL);
                } else {
                    s.push(NL);
                    s.extend_from_slice(&indent);
                    s.extend_from_slice(line);
                }
            }
            s
        };
        let mut done = Done::default();
        if let Some(cm) = some(&node.comment) {
            s.push(NL);
            s.extend(indent_comment(&comment_string(&cm), &indent));
            done.comment = true;
        } else if chomp_keep {
            done.chomp_keep = true;
        }
        Ok((s, done))
    }

    /// stringifyFlowCollection
    fn flow_collection(
        &mut self,
        items: &[Item],
        ctx: &Ctx,
        chars: (char, char),
        item_indent: S,
    ) -> Result<S, String> {
        let indent = ctx.indent.clone();
        let item_indent = step(&item_indent);
        let mut item_ctx = ctx.clone();
        item_ctx.indent = item_indent.clone();
        item_ctx.in_flow = Some(true);
        let mut req_newline = false;
        let mut lines_at_value = 0;
        let mut lines: Vec<S> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let mut comment = None;
            match item {
                Item::Node(n) if !n.raw => {
                    if n.space_before {
                        lines.push(S::new());
                    }
                    add_comment_before(&indent, &mut lines, &n.comment_before, false);
                    comment = some(&n.comment);
                }
                Item::Pair(p) => {
                    let ik = (!p.key.raw).then_some(&p.key);
                    if let Some(k) = ik {
                        if k.space_before {
                            lines.push(S::new());
                        }
                        add_comment_before(&indent, &mut lines, &k.comment_before, false);
                        if some(&k.comment).is_some() {
                            req_newline = true;
                        }
                    }
                    match p.value.as_ref().filter(|v| !v.raw) {
                        Some(v) => {
                            if let Some(cm) = some(&v.comment) {
                                comment = Some(cm);
                            }
                            if some(&v.comment_before).is_some() {
                                req_newline = true;
                            }
                        }
                        None => {
                            if value_is_null(p)
                                && let Some(k) = ik
                                && let Some(kc) = some(&k.comment)
                            {
                                comment = Some(kc);
                            }
                        }
                    }
                }
                _ => {}
            }
            if comment.is_some() {
                req_newline = true;
            }
            let (mut s, done) = self.item(item, &mut item_ctx)?;
            if done.comment {
                comment = None;
            }
            req_newline = req_newline || lines.len() > lines_at_value || has(&s, NL);
            if i + 1 < items.len() {
                s.push(c(','));
            }
            if let Some(cm) = &comment {
                let lc = line_comment(&s, &item_indent, &comment_string(cm));
                s.extend(lc);
            }
            lines.push(s);
            lines_at_value = lines.len();
        }
        let (start, end) = (c(chars.0), c(chars.1));
        if lines.is_empty() {
            return Ok(vec![start, end]);
        }
        if !req_newline {
            let len: usize = lines.iter().map(|l| l.len() + 2).sum::<usize>() + 2;
            req_newline = len as i64 > LINE_WIDTH;
        }
        if req_newline {
            let mut s = vec![start];
            for line in &lines {
                s.push(NL);
                if !line.is_empty() {
                    s.extend(u("  "));
                    s.extend_from_slice(&indent);
                    s.extend_from_slice(line);
                }
            }
            s.push(NL);
            s.extend_from_slice(&indent);
            s.push(end);
            Ok(s)
        } else {
            Ok(cat(&[&[start, SP], &lines.join(&SP), &[SP, end]]))
        }
    }

    /// stringifyPair
    fn pair(&mut self, p: &Pair, ctx: &Ctx) -> Result<(S, Done), String> {
        let all_null = ctx.all_null_values;
        let indent = ctx.indent.clone();
        let key = &p.key;
        let mut key_comment = if key.raw { None } else { some(&key.comment) };
        let value_null = value_is_null(p);
        let in_flow = ctx.in_flow();
        let mut explicit = (key.raw && raw_falsy(key))
            || (key_comment.is_some() && value_null && !in_flow)
            || key.is_collection_node()
            || match &key.kind {
                Kind::Scalar(s) if !key.raw => {
                    matches!(
                        s.ty,
                        Some(ScalarType::BlockFolded | ScalarType::BlockLiteral)
                    )
                }
                Kind::Scalar(s) => matches!(s.value, Value::Null),
                _ => true,
            };
        let mut kctx = ctx.clone();
        kctx.all_null_values = false;
        kctx.implicit_key = !explicit && !all_null;
        kctx.indent = step(&indent);
        let (mut s, kdone) = self.stringify(key, &mut kctx)?;
        let key_comment_done = kdone.comment;
        let chomp_keep = kdone.chomp_keep;
        if !explicit && !in_flow && s.len() > 1024 {
            explicit = true;
        }
        if in_flow {
            if all_null || value_null {
                let done = Done {
                    comment: key_comment_done,
                    chomp_keep: false,
                };
                let out = if s.is_empty() {
                    u("?")
                } else if explicit {
                    cat(&[&u("? "), &s])
                } else {
                    s
                };
                return Ok((out, done));
            }
        } else if all_null || (value_null && explicit) {
            let mut s = cat(&[&u("? "), &s]);
            let mut done = Done::default();
            match &key_comment {
                Some(kc) if !key_comment_done => {
                    let lc = line_comment(&s, &kctx.indent, &comment_string(kc));
                    s.extend(lc);
                }
                _ => done.chomp_keep = chomp_keep,
            }
            return Ok((s, done));
        }
        if key_comment_done {
            key_comment = None;
        }
        if explicit {
            if let Some(kc) = &key_comment {
                let lc = line_comment(&s, &kctx.indent, &comment_string(kc));
                s.extend(lc);
            }
            s = cat(&[&u("? "), &s, &[NL], &indent, &[c(':')]]);
        } else {
            s.push(c(':'));
            if let Some(kc) = &key_comment {
                let lc = line_comment(&s, &kctx.indent, &comment_string(kc));
                s.extend(lc);
            }
        }
        let null = Node::scalar(Value::Null);
        let value = p.value.as_ref().unwrap_or(&null);
        let (vsb, vcb, value_comment) = if value.raw || p.value.is_none() {
            (false, None, None)
        } else {
            (
                value.space_before,
                some(&value.comment_before),
                some(&value.comment),
            )
        };
        // A plain object yaml makes a node of here; a plain scalar it leaves as it is.
        let value_is_collection = value.is_collection();
        kctx.implicit_key = false;
        if !explicit && key_comment.is_none() && value.is_scalar_node() && p.value.is_some() {
            kctx.indent_at_start = Some(s.len() as i64 + 1);
        }
        let (vs, vdone) = self.stringify(value, &mut kctx)?;
        let value_comment_done = vdone.comment;
        let chomp_keep = vdone.chomp_keep;
        let mut ws = vec![SP];
        if key_comment.is_some() || vsb || vcb.is_some() {
            ws = if vsb { vec![NL] } else { S::new() };
            if let Some(cb) = &vcb {
                ws.push(NL);
                ws.extend(indent_comment(&comment_string(cb), &kctx.indent));
            }
            if vs.is_empty() && !in_flow {
                if ws == [NL] && value_comment.is_some() {
                    ws = vec![NL, NL];
                }
            } else {
                ws.push(NL);
                ws.extend_from_slice(&kctx.indent);
            }
        } else if !explicit && value_is_collection {
            let vs0 = vs.first().copied();
            let nl0 = vs.iter().position(|&ch| ch == NL);
            let empty = match &value.kind {
                Kind::Map(m) => m.is_empty(),
                Kind::Seq(q) => q.is_empty(),
                _ => false,
            };
            let flow = kctx.in_flow.or(value.flow).unwrap_or(empty);
            if nl0.is_some() || !flow {
                let mut has_props_line = false;
                if let Some(nl0) = nl0
                    && (vs0 == Some(c('&')) || vs0 == Some(c('!')))
                {
                    let space_from = |from: usize| {
                        vs[from.min(vs.len())..]
                            .iter()
                            .position(|&ch| ch == SP)
                            .map(|p| p + from)
                    };
                    let mut sp0 = space_from(0);
                    if vs0 == Some(c('&'))
                        && let Some(sp) = sp0
                        && sp < nl0
                        && vs.get(sp + 1) == Some(&c('!'))
                    {
                        sp0 = space_from(sp + 1);
                    }
                    if sp0.is_none_or(|sp| nl0 < sp) {
                        has_props_line = true;
                    }
                }
                if !has_props_line {
                    ws = cat(&[&[NL], &kctx.indent]);
                }
            }
        } else if vs.is_empty() || vs[0] == NL {
            ws = S::new();
        }
        s.extend(ws);
        s.extend(vs);
        let mut done = Done::default();
        if in_flow {
            done.comment = value_comment_done;
        } else if let Some(vc) = value_comment.filter(|_| !value_comment_done) {
            let lc = line_comment(&s, &kctx.indent, &comment_string(&vc));
            s.extend(lc);
        } else if chomp_keep {
            done.chomp_keep = true;
        }
        Ok((s, done))
    }
}

/// addCommentBefore
fn add_comment_before(
    indent: &[u16],
    lines: &mut Vec<S>,
    comment: &Option<String>,
    chomp_keep: bool,
) {
    let Some(mut cm) = some(comment) else {
        return;
    };
    if chomp_keep {
        let n = cm.iter().take_while(|&&ch| ch == NL).count();
        cm.drain(..n);
        if cm.is_empty() {
            return;
        }
    }
    let ic = indent_comment(&comment_string(&cm), indent);
    let n = ic.iter().take_while(|&&ch| is_space(ch)).count();
    lines.push(ic[n..].to_vec());
}

/// `Number(value)`
pub(crate) fn js_to_number(v: &Value) -> f64 {
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Num(n) => *n,
        Value::Str(s) => str_to_number(&String::from_utf16_lossy(s)),
        Value::Date(t) => *t,
        Value::Bytes(b) => str_to_number(&String::from_utf8_lossy(b)),
    }
}

/// `Number(string)`
pub(crate) fn str_to_number(s: &str) -> f64 {
    let t = s.trim_matches(is_js_space);
    if t.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(d) = t.strip_prefix(prefix) {
            if d.is_empty() || !d.chars().all(|ch| ch.is_digit(radix)) {
                return f64::NAN;
            }
            return d.chars().fold(0.0, |n, ch| {
                n * f64::from(radix) + f64::from(ch.to_digit(radix).unwrap()) // INFALLIBLE: every digit was checked against radix above
            });
        }
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if !t
        .chars()
        .all(|ch| ch.is_ascii_digit() || "+-.eE".contains(ch))
    {
        return f64::NAN;
    }
    t.parse().unwrap_or(f64::NAN)
}

/// JSON.stringify(value) for a scalar's value.
fn json_value(v: &Value) -> S {
    match v {
        Value::Null => u("null"),
        Value::Bool(b) => u(if *b { "true" } else { "false" }),
        Value::Num(n) if n.is_finite() => u(&js_number(*n)),
        Value::Num(_) => u("null"),
        Value::Str(s) => json_quote(s),
        Value::Date(t) if t.is_finite() => json_quote(&u(&js_json::iso_date(*t))),
        Value::Date(_) => u("null"),
        Value::Bytes(b) => u(&format!(
            "{{\"type\":\"Buffer\",\"data\":{}}}",
            serde_json::json!(b)
        )),
    }
}

/// stringifyNumber
fn stringify_number(s: &Scalar, tag: Option<&str>) -> S {
    let num = js_to_number(&s.value);
    if !num.is_finite() {
        return u(if num.is_nan() {
            ".nan"
        } else if num < 0.0 {
            "-.inf"
        } else {
            ".inf"
        });
    }
    let mut n = match s.value {
        Value::Num(x) if x == 0.0 && x.is_sign_negative() => u("-0"),
        _ => json_value(&s.value),
    };
    let digit_start = {
        let d = if n.first() == Some(&c('-')) { 1 } else { 0 };
        n.get(d).is_some_and(|&ch| (c('0')..=c('9')).contains(&ch))
    };
    let mfd = s.min_fraction_digits.unwrap_or(0);
    if s.format.is_none()
        && mfd > 0
        && tag.is_none_or(|t| t.is_empty() || t == "tag:yaml.org,2002:float")
        && digit_start
        && !has(&n, c('e'))
    {
        let i = match n.iter().position(|&ch| ch == c('.')) {
            Some(i) => i,
            None => {
                n.push(c('.'));
                n.len() - 1
            }
        };
        let have = n.len() - i - 1;
        n.extend(std::iter::repeat_n(c('0'), mfd.saturating_sub(have)));
    }
    n
}

/// `n.toString(radix)` for a whole number n >= 0, radix 8 or 16.
fn radix_string(n: f64, bits: u32) -> String {
    if n < 18_446_744_073_709_551_616.0 {
        let v = n as u64;
        return if bits == 3 {
            format!("{v:o}")
        } else {
            format!("{v:x}")
        };
    }
    // n = m * 2^e exactly: the digits of m's binary form followed by e zeros.
    let raw = n.to_bits();
    let e = ((raw >> 52) & 0x7ff) as i64 - 1075;
    let m = (raw & ((1 << 52) - 1)) | (1 << 52);
    let mut bin: Vec<u8> = format!("{m:b}").into_bytes();
    bin.extend(std::iter::repeat_n(b'0', e as usize));
    let pad = (bits as usize - bin.len() % bits as usize) % bits as usize;
    let mut padded = vec![b'0'; pad];
    padded.extend(bin);
    padded
        .chunks(bits as usize)
        .map(|ch| {
            let d = ch.iter().fold(0u32, |a, &b| a * 2 + u32::from(b - b'0'));
            char::from_digit(d, 16).unwrap() // INFALLIBLE: a nibble is under 16
        })
        .collect()
}

/// `num.toExponential()`
fn to_exponential(n: f64) -> String {
    let s = format!("{n:e}");
    match s.split_once('e') {
        Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"),
        _ => s,
    }
}

/// The core schema's stringify for a scalar that is not a string.
fn scalar_tag(t: TagObj, s: &Scalar, tag: Option<&str>) -> Result<S, String> {
    let source = s.source.as_deref().filter(|x| !x.is_empty());
    Ok(match t {
        TagObj::Null => match &s.source {
            Some(src) if crate::scalar::tests_as(src, "null") => src.clone(),
            _ => u("null"),
        },
        TagObj::Bool => {
            if let Some(src) = source
                && crate::scalar::tests_as(src, "bool")
            {
                let sv = src[0] == c('t') || src[0] == c('T');
                if s.value == Value::Bool(sv) {
                    return Ok(src.to_vec());
                }
            }
            let truthy = match &s.value {
                Value::Null => false,
                Value::Bool(b) => *b,
                Value::Num(n) => *n != 0.0 && !n.is_nan(),
                Value::Str(x) => !x.is_empty(),
                Value::Date(_) | Value::Bytes(_) => true,
            };
            u(if truthy { "true" } else { "false" })
        }
        TagObj::IntOct | TagObj::IntHex => match s.value {
            Value::Num(n) if n.is_finite() && n.fract() == 0.0 && n >= 0.0 => {
                let (prefix, bits) = if t == TagObj::IntOct {
                    ("0o", 3)
                } else {
                    ("0x", 4)
                };
                u(&format!("{prefix}{}", radix_string(n, bits)))
            }
            _ => stringify_number(s, tag),
        },
        TagObj::FloatExp => {
            let num = js_to_number(&s.value);
            if num.is_finite() {
                u(&to_exponential(num))
            } else {
                stringify_number(s, tag)
            }
        }
        TagObj::Int | TagObj::FloatNaN | TagObj::Float => stringify_number(s, tag),
        TagObj::Str | TagObj::Map | TagObj::Seq => unreachable!(), // INFALLIBLE: the caller writes strings and collections itself
    })
}

/// `String(value)`
fn string_of(v: &Value) -> S {
    match v {
        Value::Str(s) => s.clone(),
        Value::Num(n) => u(&js_number(*n)),
        other => json_value(other),
    }
}

/// stringifyString
fn string(s: &Scalar, comment: Option<S>, ctx: &mut Ctx) -> (S, Done) {
    let value = string_of(&s.value);
    let mut ty = s.ty;
    if ty != Some(ScalarType::QuoteDouble)
        && (value
            .iter()
            .any(|&ch| matches!(ch, 0..=8 | 0x0b..=0x1f | 0x7f..=0x9f))
            || has_lone_surrogate(&value))
    {
        ty = Some(ScalarType::QuoteDouble);
    }
    let none = Done::default();
    match ty.unwrap_or(ScalarType::Plain) {
        ScalarType::BlockFolded | ScalarType::BlockLiteral => {
            if ctx.implicit_key || ctx.in_flow() {
                (quoted(&value, ctx), none)
            } else {
                block(&value, s.ty, comment, ctx)
            }
        }
        ScalarType::QuoteDouble => (double(&value, ctx), none),
        ScalarType::QuoteSingle => (single(&value, ctx), none),
        ScalarType::Plain => plain(&value, s.ty, comment, ctx),
    }
}

fn doc_indent(value: &[u16], ctx: &Ctx) -> S {
    if !ctx.indent.is_empty() {
        ctx.indent.clone()
    } else if has_document_marker(value) {
        u("  ")
    } else {
        S::new()
    }
}

/// quotedString
fn quoted(value: &[u16], ctx: &Ctx) -> S {
    if has(value, c('"')) && !has(value, c('\'')) {
        single(value, ctx)
    } else {
        double(value, ctx)
    }
}

/// doubleQuotedString
fn double(value: &[u16], ctx: &Ctx) -> S {
    let json = json_quote(value);
    let indent = doc_indent(value, ctx);
    let at = |i: usize| json.get(i).copied();
    let slice = |a: usize, b: usize| {
        json[a.min(json.len())..b.min(json.len()).max(a.min(json.len()))].to_vec()
    };
    let mut out = S::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while let Some(mut ch) = at(i) {
        if ch == SP && at(i + 1) == Some(c('\\')) && at(i + 2) == Some(c('n')) {
            out.extend(slice(start, i));
            out.extend(u("\\ "));
            i += 1;
            start = i;
            ch = c('\\');
        }
        if ch == c('\\') {
            match at(i + 1) {
                Some(0x75) => {
                    out.extend(slice(start, i));
                    let code = String::from_utf16_lossy(&slice(i + 2, i + 6));
                    let esc = match code.as_str() {
                        "0000" => u("\\0"),
                        "0007" => u("\\a"),
                        "000b" => u("\\v"),
                        "001b" => u("\\e"),
                        "0085" => u("\\N"),
                        "00a0" => u("\\_"),
                        "2028" => u("\\L"),
                        "2029" => u("\\P"),
                        _ if code.starts_with("00") => u(&format!("\\x{}", &code[2..])),
                        _ => slice(i, i + 6),
                    };
                    out.extend(esc);
                    i += 5;
                    start = i + 1;
                }
                Some(0x6e) => {
                    if ctx.implicit_key
                        || at(i + 2) == Some(c('"'))
                        || json.len() < MULTILINE_DOUBLE_MIN
                    {
                        i += 1;
                    } else {
                        // Folding eats the first newline.
                        out.extend(slice(start, i));
                        out.extend([NL, NL]);
                        while at(i + 2) == Some(c('\\'))
                            && at(i + 3) == Some(c('n'))
                            && at(i + 4) != Some(c('"'))
                        {
                            out.push(NL);
                            i += 2;
                        }
                        out.extend_from_slice(&indent);
                        if at(i + 2) == Some(SP) {
                            out.push(c('\\'));
                        }
                        i += 1;
                        start = i + 1;
                    }
                }
                _ => i += 1,
            }
        }
        i += 1;
    }
    let s = if start > 0 {
        cat(&[&out, &slice(start, json.len())])
    } else {
        json.clone()
    };
    if ctx.implicit_key {
        return s;
    }
    fold(&s, &indent, Fold::Quoted, ctx.indent_at_start).0
}

/// singleQuotedString
fn single(value: &[u16], ctx: &Ctx) -> S {
    let around_newline = value.windows(2).any(|w| {
        (matches!(w[0], SP | TAB) && w[1] == NL) || (w[0] == NL && matches!(w[1], SP | TAB))
    });
    if (ctx.implicit_key && has(value, NL)) || around_newline {
        return double(value, ctx);
    }
    let indent = doc_indent(value, ctx);
    let mut doubled = S::new();
    for &ch in value {
        doubled.push(ch);
        if ch == c('\'') {
            doubled.push(ch);
        }
    }
    let res = cat(&[
        &[c('\'')],
        &after_newlines(&doubled, &cat(&[&[NL], &indent])),
        &[c('\'')],
    ]);
    if ctx.implicit_key {
        return res;
    }
    fold(&res, &indent, Fold::Flow, ctx.indent_at_start).0
}

fn line_length_over_limit(value: &[u16], indent: i64) -> bool {
    let limit = LINE_WIDTH - indent;
    let len = value.len() as i64;
    if len <= limit {
        return false;
    }
    let mut start = 0i64;
    for (i, &ch) in value.iter().enumerate() {
        let i = i as i64;
        if ch == NL {
            if i - start > limit {
                return true;
            }
            start = i + 1;
            if len - start <= limit {
                return false;
            }
        }
    }
    true
}

/// blockString
fn block(value: &[u16], ty: Option<ScalarType>, comment: Option<S>, ctx: &Ctx) -> (S, Done) {
    let mut done = Done::default();
    // `/\n[\t ]+$/`: a last line of only blanks reads back only when quoted.
    if let Some(nl) = value.iter().rposition(|&ch| ch == NL)
        && nl + 1 < value.len()
        && value[nl + 1..].iter().all(|&ch| ch == SP || ch == TAB)
    {
        return (quoted(value, ctx), done);
    }
    let indent = if !ctx.indent.is_empty() {
        ctx.indent.clone()
    } else if ctx.force_block_indent || has_document_marker(value) {
        u("  ")
    } else {
        S::new()
    };
    let literal = match ty {
        Some(ScalarType::BlockFolded) => false,
        Some(ScalarType::BlockLiteral) => true,
        _ => !line_length_over_limit(value, indent.len() as i64),
    };
    if value.is_empty() {
        return (u(if literal { "|\n" } else { ">\n" }), done);
    }
    let mut end_start = value.len();
    while end_start > 0 && matches!(value[end_start - 1], NL | TAB | SP) {
        end_start -= 1;
    }
    let mut end: S = value[end_start..].to_vec();
    let chomp = match end.iter().position(|&ch| ch == NL) {
        None => "-",
        Some(p) if end_start == 0 || p != end.len() - 1 => {
            done.chomp_keep = true;
            "+"
        }
        _ => "",
    };
    let mut body: S = value[..end_start].to_vec();
    if !end.is_empty() {
        if end.last() == Some(&NL) {
            end.pop();
        }
        // blockEndNewlines: a run of newlines not at the end takes the indent after it.
        let mut e = S::new();
        for (i, &ch) in end.iter().enumerate() {
            e.push(ch);
            if ch == NL && end.get(i + 1).is_some_and(|&n| n != NL) {
                e.extend_from_slice(&indent);
            }
        }
        end = e;
    }
    let mut start_with_space = false;
    let mut start_len = 0;
    for (i, &ch) in body.iter().enumerate() {
        match ch {
            SP => start_with_space = true,
            NL => start_len = i + 1,
            _ => break,
        }
    }
    let rest = body.split_off(start_len);
    let start = after_newlines(&body, &indent);
    let body = rest;
    let size = if indent.is_empty() { "1" } else { "2" };
    let mut header = u(&format!(
        "{}{chomp}",
        if start_with_space { size } else { "" }
    ));
    if let Some(cm) = comment {
        // `comment.replace(/ ?[\r\n]+/g, ' ')`
        let mut flat = S::new();
        let mut i = 0;
        while i < cm.len() {
            let sp = cm[i] == SP && matches!(cm.get(i + 1), Some(&NL | &CR));
            let j = if sp { i + 1 } else { i };
            if matches!(cm.get(j), Some(&NL | &CR)) {
                let mut k = j;
                while k < cm.len() && matches!(cm[k], NL | CR) {
                    k += 1;
                }
                flat.push(SP);
                i = k;
            } else {
                flat.push(cm[i]);
                i += 1;
            }
        }
        header.push(SP);
        header.extend(comment_string(&flat));
        done.comment = true;
    }
    if !literal {
        let folded = after_newlines(&more_indented(&before_newlines(&body)), &indent);
        let text = cat(&[&start, &folded, &end]);
        let (out, overflow) = fold(&text, &indent, Fold::Block, Some(ctx.indent.len() as i64));
        if !overflow || ty == Some(ScalarType::BlockFolded) {
            return (cat(&[&[c('>')], &header, &[NL], &indent, &out]), done);
        }
    }
    let body = after_newlines(&body, &indent);
    (
        cat(&[&[c('|')], &header, &[NL], &indent, &start, &body, &end]),
        done,
    )
}

/// `.replace(/(?:^|\n)([\t ].*)(?:([\n\t ]*)\n(?![\n\t ]))?/g, '$1$2')`: a more-indented line
/// keeps its line breaks unfolded.
fn more_indented(s: &[u16]) -> S {
    let blank = |i: usize| s.get(i).is_some_and(|&x| x == SP || x == TAB);
    let mut out = S::new();
    let mut p = 0;
    while p < s.len() {
        let line = if p == 0 && blank(0) {
            Some(0)
        } else if s[p] == NL && blank(p + 1) {
            Some(p + 1)
        } else {
            None
        };
        let Some(g1) = line else {
            out.push(s[p]);
            p += 1;
            continue;
        };
        let mut e = g1;
        while e < s.len() && !is_line_end(s[e]) {
            e += 1;
        }
        out.extend_from_slice(&s[g1..e]);
        let mut w = e;
        while w < s.len() && matches!(s[w], NL | TAB | SP) {
            w += 1;
        }
        if w > e && s[w - 1] == NL {
            out.extend_from_slice(&s[e..w - 1]);
            p = w;
        } else {
            p = e;
        }
    }
    out
}

/// What a plain scalar cannot start with, hold or end with.
fn not_plain(v: &[u16]) -> bool {
    let Some(&first) = v.first() else {
        return false;
    };
    if u("\n\t ,[]{}#&*!|>'\"%@\u{60}").contains(&first) {
        return true;
    }
    if (first == c('?') || first == c('-')) && (v.len() == 1 || matches!(v[1], SP | TAB)) {
        return true;
    }
    let inside = v.windows(2).any(|w| {
        (matches!(w[0], NL | 0x3a) && matches!(w[1], SP | TAB))
            || (matches!(w[0], SP | TAB) && w[1] == NL)
            || (matches!(w[0], NL | TAB | SP) && w[1] == c('#'))
    });
    inside || matches!(v.last(), Some(&(NL | TAB | SP | 0x3a)))
}

/// plainString
fn plain(value: &[u16], ty: Option<ScalarType>, comment: Option<S>, ctx: &mut Ctx) -> (S, Done) {
    let none = Done::default();
    let implicit = ctx.implicit_key;
    let in_flow = ctx.in_flow();
    if (implicit && has(value, NL)) || (in_flow && value.iter().any(|&ch| u("[]{},").contains(&ch)))
    {
        return (quoted(value, ctx), none);
    }
    if not_plain(value) {
        return if implicit || in_flow || !has(value, NL) {
            (quoted(value, ctx), none)
        } else {
            block(value, ty, comment, ctx)
        };
    }
    if !implicit && !in_flow && ty != Some(ScalarType::Plain) && has(value, NL) {
        return block(value, ty, comment, ctx);
    }
    if has_document_marker(value) {
        if ctx.indent.is_empty() {
            ctx.force_block_indent = true;
            return block(value, ty, comment, ctx);
        } else if implicit && ctx.indent == u("  ") {
            return (quoted(value, ctx), none);
        }
    }
    let s = after_newlines(value, &cat(&[&[NL], &ctx.indent]));
    if ctx.actual_string && crate::scalar::reads_as_other(&String::from_utf16_lossy(&s)) {
        return (quoted(value, ctx), none);
    }
    if implicit {
        return (s, none);
    }
    (
        fold(&s, &ctx.indent, Fold::Flow, ctx.indent_at_start).0,
        none,
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Fold {
    Flow,
    Block,
    Quoted,
}

fn is_ws(ch: Option<u16>) -> bool {
    matches!(ch, Some(SP | NL | TAB))
}

/// foldFlowLines: the text in lines of at most 80 columns, and whether a line overflowed.
fn fold(text: &[u16], indent: &[u16], mode: Fold, indent_at_start: Option<i64>) -> (S, bool) {
    let t = text;
    let at = |i: i64| usize::try_from(i).ok().and_then(|i| t.get(i).copied());
    let ind = indent.len() as i64;
    let end_step = (1 + MIN_CONTENT_WIDTH).max(1 + LINE_WIDTH - ind);
    let len = t.len() as i64;
    if len <= end_step {
        return (text.to_vec(), false);
    }
    let mut folds: Vec<i64> = Vec::new();
    let mut escaped: Vec<i64> = Vec::new();
    let mut end = LINE_WIDTH - ind;
    if let Some(start) = indent_at_start {
        if start > LINE_WIDTH - 2.max(MIN_CONTENT_WIDTH) {
            folds.push(0);
        } else {
            end = LINE_WIDTH - start;
        }
    }
    let mut split: Option<i64> = None;
    let mut prev: Option<u16> = None;
    let mut overflow = false;
    let mut i: i64 = -1;
    let (mut esc_start, mut esc_end) = (-1i64, -1i64);
    if mode == Fold::Block {
        i = more_indented_lines(t, i, ind);
        if i != -1 {
            end = i + end_step;
        }
    }
    loop {
        i += 1;
        let Some(first) = at(i) else { break };
        let mut ch = Some(first);
        if mode == Fold::Quoted && first == c('\\') {
            esc_start = i;
            i += match at(i + 1) {
                Some(0x78) => 3,
                Some(0x75) => 5,
                Some(0x55) => 9,
                _ => 1,
            };
            esc_end = i;
        }
        if first == NL {
            if mode == Fold::Block {
                i = more_indented_lines(t, i, ind);
            }
            end = i + ind + end_step;
            split = None;
        } else {
            if first == SP && prev.is_some() && !is_ws(prev) {
                let next = at(i + 1);
                if next.is_some() && !is_ws(next) {
                    split = Some(i);
                }
            }
            if i >= end {
                if let Some(s) = split.filter(|&s| s != 0) {
                    folds.push(s);
                    end = s + end_step;
                    split = None;
                } else if mode == Fold::Quoted {
                    // Blanks at the end may stretch past the width.
                    while prev == Some(SP) || prev == Some(TAB) {
                        prev = ch;
                        i += 1;
                        ch = at(i);
                        overflow = true;
                    }
                    let j = if i > esc_end + 1 {
                        i - 2
                    } else {
                        esc_start - 1
                    };
                    if escaped.contains(&j) {
                        return (text.to_vec(), overflow);
                    }
                    folds.push(j);
                    escaped.push(j);
                    end = j + end_step;
                    split = None;
                } else {
                    overflow = true;
                }
            }
        }
        prev = ch;
    }
    if folds.is_empty() {
        return (text.to_vec(), overflow);
    }
    let slice = |a: i64, b: i64| {
        let (a, b) = (a.clamp(0, len) as usize, b.clamp(0, len) as usize);
        t[a..b.max(a)].to_vec()
    };
    let mut res = slice(0, folds[0]);
    for (k, &f) in folds.iter().enumerate() {
        let e = match folds.get(k + 1) {
            Some(&n) if n != 0 => n,
            _ => len,
        };
        if f == 0 {
            res = cat(&[&[NL], indent, &slice(0, e)]);
        } else {
            if mode == Fold::Quoted && escaped.contains(&f) {
                res.push(t[f as usize]);
                res.push(c('\\'));
            }
            res.push(NL);
            res.extend_from_slice(indent);
            res.extend(slice(f + 1, e));
        }
    }
    (res, overflow)
}

/// consumeMoreIndentedLines
fn more_indented_lines(t: &[u16], mut i: i64, indent: i64) -> i64 {
    let at = |i: i64| usize::try_from(i).ok().and_then(|i| t.get(i).copied());
    let mut end = i;
    let mut start = i + 1;
    let mut ch = at(start);
    while ch == Some(SP) || ch == Some(TAB) {
        if i < start + indent {
            i += 1;
            ch = at(i);
        } else {
            loop {
                i += 1;
                ch = at(i);
                if ch.is_none() || ch == Some(NL) {
                    break;
                }
            }
            end = i;
            start = i + 1;
            ch = at(start);
        }
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_take_their_marks() {
        assert_eq!(comment_string(&u(" a\n\n \nb")), u("# a\n\n#\n#b"));
        assert_eq!(indent_comment(&u("#a\n\n#b"), &u("  ")), u("  #a\n\n  #b"));
    }

    #[test]
    fn numbers_print_as_yaml_writes_them() {
        assert_eq!(radix_string(31.0, 4), "1f");
        assert_eq!(
            radix_string(2f64.powi(70), 4),
            format!("4{}", "0".repeat(17))
        );
        assert_eq!(to_exponential(1000.0), "1e+3");
        assert_eq!(to_exponential(1.5e-7), "1.5e-7");
        assert_eq!(str_to_number(" 0x1F "), 31.0);
    }
}
