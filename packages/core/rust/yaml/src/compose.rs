//! compose/: the composer (composer.ts, compose-doc.ts, compose-node.ts, compose-collection.ts,
//! resolve-props.ts, resolve-end.ts, resolve-block-map.ts, resolve-block-seq.ts,
//! resolve-flow-collection.ts and their util-* helpers): the syntax tree to documents and errors.

#![forbid(unsafe_code)]

use crate::cst::{St, Token, Ty};
use crate::directives::Directives;
use crate::document::Document;
use crate::errors::YamlError;
use crate::nodes::{Kind, Node, Pair, Value, add_comment};
use crate::scalar::{KNOWN, KNOWN_COLLECTION};

const MAP: &str = "tag:yaml.org,2002:map";
const SEQ: &str = "tag:yaml.org,2002:seq";

/// What `resolveProps` reads of its `next` token.
#[derive(Clone, Copy)]
pub struct Next {
    name: &'static str,
    offset: usize,
    empty_scalar: bool,
}

impl Next {
    fn of_token(t: &Token) -> Next {
        Next {
            name: t.type_name(),
            offset: t.offset(),
            empty_scalar: matches!(t, Token::FlowScalar { ty: Ty::Scalar, src, .. } if src.0 == src.1),
        }
    }

    fn of_st(st: &St) -> Next {
        Next {
            name: st.ty.name(),
            offset: st.offset,
            empty_scalar: false,
        }
    }
}

/// `key ?? sep?.[0]`.
fn next_of(key: Option<&Token>, sep: Option<&Vec<St>>) -> Option<Next> {
    key.map(Next::of_token)
        .or_else(|| sep.and_then(|s| s.first()).map(Next::of_st))
}

#[derive(Default, Clone)]
pub struct Props {
    pub comma: Option<St>,
    pub found: Option<St>,
    pub space_before: bool,
    pub comment: String,
    pub has_newline: bool,
    pub anchor: Option<St>,
    pub tag: Option<St>,
    pub newline_after_prop: Option<St>,
    pub end: usize,
    pub start: usize,
}

pub struct PropsOpts<'f> {
    pub flow: Option<&'f str>,
    pub indicator: Ty,
    pub next: Option<Next>,
    pub offset: usize,
    pub parent_indent: i64,
    pub start_on_newline: bool,
}

pub struct Composer<'a> {
    pub b: &'a [u16],
    pub errors: Vec<YamlError>,
    pub warnings: Vec<YamlError>,
    prelude: Vec<(usize, usize)>,
    at_directives: bool,
    directives: Directives,
    /// The directives of the document being composed, for its tags.
    pub(crate) doc_directives: Directives,
    pub at_root: bool,
    pub at_key: bool,
    unsupported: Option<String>,
    doc: Option<Document>,
    docs: Vec<Document>,
}

fn text(b: &[u16], (s, e): (usize, usize)) -> String {
    String::from_utf16_lossy(&b[s..e])
}

impl<'a> Composer<'a> {
    /// `Composer.compose(tokens, forceDoc = true, endOffset)`: every document of the stream.
    pub fn compose(b: &'a [u16], tokens: Vec<Token>, end_offset: usize) -> Vec<Document> {
        let mut c = Composer {
            b,
            errors: Vec::new(),
            warnings: Vec::new(),
            prelude: Vec::new(),
            at_directives: false,
            directives: Directives::default(),
            doc_directives: Directives::default(),
            at_root: true,
            at_key: false,
            unsupported: None,
            doc: None,
            docs: Vec::new(),
        };
        for token in &tokens {
            c.next(token);
        }
        if let Some(mut doc) = c.doc.take() {
            c.decorate(&mut doc, true);
            c.docs.push(doc);
        } else {
            let mut doc = Document::new(c.directives.at_document());
            if c.at_directives {
                c.on_error(
                    [end_offset, end_offset + 1],
                    "MISSING_CHAR",
                    "Missing directives-end indicator line".into(),
                    false,
                );
            }
            doc.range = [0, end_offset, end_offset];
            c.decorate(&mut doc, false);
            c.docs.push(doc);
        }
        c.docs
    }

    pub fn on_error(
        &mut self,
        pos: [usize; 2],
        code: &'static str,
        message: String,
        warning: bool,
    ) {
        let e = YamlError {
            code,
            pos,
            message,
            units: None,
            warning,
            line_pos: None,
        };
        if warning {
            self.warnings.push(e);
        } else {
            self.errors.push(e);
        }
    }

    /// Whether the document reads with the yaml-1.1 schema, whose merge tag is on by default.
    pub(crate) fn merges(&self) -> bool {
        self.doc_directives.explicit && self.doc_directives.version == "1.1"
    }

    pub fn unsupported(&mut self, what: String) {
        self.unsupported.get_or_insert(what);
    }

    pub fn pos_st(&self, st: &St) -> [usize; 2] {
        [st.offset, st.offset + st.len()]
    }

    /// `getErrorPos(token)`: a token without a source string counts one.
    pub fn pos_token(&self, t: &Token) -> [usize; 2] {
        let o = t.offset();
        [o, o + t.src().map_or(1, |(s, e)| e - s)]
    }

    pub fn tag_name(&mut self, st: &St) -> Option<String> {
        let source = text(self.b, st.src);
        let pos = self.pos_st(st);
        let mut msgs = Vec::new();
        let name = self.doc_directives.tag_name(&source, |m| msgs.push(m));
        for m in msgs {
            self.on_error(pos, "TAG_RESOLVE_FAILED", m, false);
        }
        // An empty name (`!<>`) is falsy where yaml tests it.
        name.filter(|n| !n.is_empty())
    }

    fn parse_prelude(&self) -> (String, bool) {
        let mut comment = String::new();
        let mut at_comment = false;
        let mut after_empty_line = false;
        let mut i = 0;
        while i < self.prelude.len() {
            let source = text(self.b, self.prelude[i]);
            if let Some(rest) = source.strip_prefix('#') {
                if !comment.is_empty() {
                    comment.push_str(if after_empty_line { "\n\n" } else { "\n" });
                }
                comment.push_str(if rest.is_empty() { " " } else { rest });
                at_comment = true;
                after_empty_line = false;
            } else if source.starts_with('%') {
                let next_is_comment = self
                    .prelude
                    .get(i + 1)
                    .is_some_and(|&(s, e)| s < e && self.b[s] == u16::from(b'#'));
                if !next_is_comment {
                    i += 1;
                }
                at_comment = false;
            } else {
                // This may be wrong after doc-end, but in that case it doesn't matter
                if !at_comment {
                    after_empty_line = true;
                }
                at_comment = false;
            }
            i += 1;
        }
        (comment, after_empty_line)
    }

    fn decorate(&mut self, doc: &mut Document, after_doc: bool) {
        let (comment, after_empty_line) = self.parse_prelude();
        if !comment.is_empty() {
            if after_doc {
                doc.comment = Some(match doc.comment.take() {
                    Some(dc) if !dc.is_empty() => format!("{dc}\n{comment}"),
                    _ => comment,
                });
            } else if after_empty_line
                || doc.directives.doc_start == Some(true)
                || doc.contents.is_none()
            {
                doc.comment_before = Some(comment);
            } else {
                let dc = doc.contents.as_mut().unwrap(); // INFALLIBLE: the branch above takes a document with no contents
                let first = match &mut dc.kind {
                    Kind::Map(items) if dc.flow != Some(true) && !items.is_empty() => {
                        Some(&mut items[0].key)
                    }
                    Kind::Seq(items) if dc.flow != Some(true) && !items.is_empty() => {
                        Some(&mut items[0])
                    }
                    _ => None,
                };
                let it = match first {
                    Some(it) => it,
                    None => dc,
                };
                it.comment_before = Some(match it.comment_before.take() {
                    Some(cb) if !cb.is_empty() => format!("{comment}\n{cb}"),
                    _ => comment,
                });
            }
        }
        if after_doc {
            doc.errors.append(&mut self.errors);
            doc.warnings.append(&mut self.warnings);
        } else {
            doc.errors = std::mem::take(&mut self.errors);
            doc.warnings = std::mem::take(&mut self.warnings);
        }
        if let Some(u) = self.unsupported.take() {
            doc.unsupported.get_or_insert(u);
        }
        self.prelude.clear();
    }

    fn next(&mut self, token: &Token) {
        match token {
            Token::Src(st) if st.ty == Ty::Directive => {
                let source = text(self.b, st.src);
                let base = self.pos_st(st);
                let mut errs = Vec::new();
                self.directives.add(&source, |offset, message, warning| {
                    errs.push((offset, message, warning))
                });
                for (offset, message, warning) in errs {
                    self.on_error(
                        [base[0] + offset, base[1]],
                        "BAD_DIRECTIVE",
                        message,
                        warning,
                    );
                }
                self.prelude.push(st.src);
                self.at_directives = true;
            }
            Token::Document { offset, .. } => {
                let mut doc = self.compose_doc(token);
                if self.at_directives && doc.directives.doc_start != Some(true) {
                    self.on_error(
                        [*offset, offset + 1],
                        "MISSING_CHAR",
                        "Missing directives-end/doc-start indicator line".into(),
                        false,
                    );
                }
                self.decorate(&mut doc, false);
                if let Some(prev) = self.doc.take() {
                    self.docs.push(prev);
                }
                self.doc = Some(doc);
                self.at_directives = false;
            }
            Token::Src(st) if matches!(st.ty, Ty::ByteOrderMark | Ty::Space) => {}
            Token::Src(st) if matches!(st.ty, Ty::Comment | Ty::Newline) => {
                self.prelude.push(st.src)
            }
            Token::Error { message, src, .. } => {
                let msg = if src.0 < src.1 {
                    format!("{message}: {}", js_quote(&self.b[src.0..src.1]))
                } else {
                    message.clone()
                };
                let error = YamlError {
                    code: "UNEXPECTED_TOKEN",
                    pos: self.pos_token(token),
                    message: msg,
                    units: None,
                    warning: false,
                    line_pos: None,
                };
                match &mut self.doc {
                    Some(doc) if !self.at_directives => doc.errors.push(error),
                    _ => self.errors.push(error),
                }
            }
            Token::DocEnd { offset, src, end } => {
                let Some(mut doc) = self.doc.take() else {
                    let pos = self.pos_token(token);
                    self.on_error(
                        pos,
                        "UNEXPECTED_TOKEN",
                        "Unexpected doc-end without preceding document".into(),
                        false,
                    );
                    return;
                };
                doc.directives.doc_end = true;
                let (comment, end_offset) =
                    self.resolve_end(end.as_deref(), offset + (src.1 - src.0), true);
                self.decorate(&mut doc, true);
                if !comment.is_empty() {
                    doc.comment = Some(match doc.comment.take() {
                        Some(dc) if !dc.is_empty() => format!("{dc}\n{comment}"),
                        _ => comment,
                    });
                }
                doc.range[2] = end_offset;
                self.doc = Some(doc);
            }
            other => {
                let pos = self.pos_token(other);
                self.errors.push(YamlError {
                    code: "UNEXPECTED_TOKEN",
                    pos,
                    message: format!("Unsupported token {}", other.type_name()),
                    units: None,
                    warning: false,
                    line_pos: None,
                });
            }
        }
    }

    fn compose_doc(&mut self, token: &Token) -> Document {
        let Token::Document {
            offset,
            start,
            value,
            end,
        } = token
        else {
            unreachable!() // INFALLIBLE: the caller passes a document token
        };
        let mut doc = Document::new(self.directives.at_document());
        doc.yaml11 = doc.directives.explicit && doc.directives.version == "1.1";
        self.doc_directives = doc.directives.clone();
        self.at_key = false;
        self.at_root = true;
        let next = value
            .as_deref()
            .map(Next::of_token)
            .or_else(|| end.as_ref().and_then(|e| e.first()).map(Next::of_st));
        let props = self.resolve_props(
            start,
            PropsOpts {
                flow: None,
                indicator: Ty::DocStart,
                next,
                offset: *offset,
                parent_indent: 0,
                start_on_newline: true,
            },
        );
        if props.found.is_some() {
            doc.directives.doc_start = Some(true);
            if matches!(
                value.as_deref(),
                Some(Token::BlockMap { .. } | Token::BlockSeq { .. })
            ) && !props.has_newline
            {
                self.on_error(
                    [props.end, props.end + 1],
                    "MISSING_CHAR",
                    "Block collection cannot start on same line with directives-end marker".into(),
                    false,
                );
            }
        }
        let contents = match value.as_deref() {
            Some(v) => self.compose_node(v, &props),
            None => self.compose_empty_node(props.end, Some(start), None, &props),
        };
        let content_end = contents.range()[2];
        let (comment, end_offset) = self.resolve_end(end.as_deref(), content_end, false);
        if !comment.is_empty() {
            doc.comment = Some(comment);
        }
        doc.contents = Some(contents);
        doc.range = [*offset, content_end, end_offset];
        doc
    }

    /// `resolveProps(tokens, opts)`.
    pub fn resolve_props(&mut self, tokens: &[St], o: PropsOpts) -> Props {
        let mut p = Props::default();
        let mut at_newline = o.start_on_newline;
        let mut has_space = o.start_on_newline;
        let mut comment_sep = String::new();
        let mut req_space = false;
        let mut tab: Option<St> = None;
        let mut start = None;
        for token in tokens {
            if req_space {
                if !matches!(token.ty, Ty::Space | Ty::Newline | Ty::Comma) {
                    self.on_error(
                        [token.offset, token.offset + 1],
                        "MISSING_CHAR",
                        "Tags and anchors must be separated from the next token by white space"
                            .into(),
                        false,
                    );
                }
                req_space = false;
            }
            if let Some(t) = tab.take()
                && at_newline
                && token.ty != Ty::Comment
                && token.ty != Ty::Newline
            {
                let pos = self.pos_st(&t);
                self.on_error(
                    pos,
                    "TAB_AS_INDENT",
                    "Tabs are not allowed as indentation".into(),
                    false,
                );
            }
            let source = text(self.b, token.src);
            match token.ty {
                Ty::Space => {
                    // At the doc level, tabs at line start may be parsed
                    // as leading white space rather than indentation.
                    // In a flow collection, only the parser handles indent.
                    if o.flow.is_none()
                        && (o.indicator != Ty::DocStart
                            || o.next.is_none_or(|n| n.name != "flow-collection"))
                        && source.contains('\t')
                    {
                        tab = Some(*token);
                    }
                    has_space = true;
                }
                Ty::Comment => {
                    if !has_space {
                        let pos = self.pos_st(token);
                        self.on_error(pos, "MISSING_CHAR", "Comments must be separated from other tokens by white space characters".into(), false);
                    }
                    let cb = if source.len() > 1 { &source[1..] } else { " " };
                    if p.comment.is_empty() {
                        p.comment = cb.to_string();
                    } else {
                        p.comment.push_str(&comment_sep);
                        p.comment.push_str(cb);
                    }
                    comment_sep.clear();
                    at_newline = false;
                }
                Ty::Newline => {
                    if at_newline {
                        if !p.comment.is_empty() {
                            p.comment.push_str(&source);
                        } else if p.found.is_none() || o.indicator != Ty::SeqItemInd {
                            p.space_before = true;
                        }
                    } else {
                        comment_sep.push_str(&source);
                    }
                    at_newline = true;
                    p.has_newline = true;
                    if p.anchor.is_some() || p.tag.is_some() {
                        p.newline_after_prop = Some(*token);
                    }
                    has_space = true;
                }
                Ty::Anchor => {
                    if p.anchor.is_some() {
                        let pos = self.pos_st(token);
                        self.on_error(
                            pos,
                            "MULTIPLE_ANCHORS",
                            "A node can have at most one anchor".into(),
                            false,
                        );
                    }
                    if source.ends_with(':') {
                        let at = token.offset + token.len() - 1;
                        self.on_error(
                            [at, at + 1],
                            "BAD_ALIAS",
                            "Anchor ending in : is ambiguous".into(),
                            true,
                        );
                    }
                    p.anchor = Some(*token);
                    start.get_or_insert(token.offset);
                    at_newline = false;
                    has_space = false;
                    req_space = true;
                }
                Ty::Tag => {
                    if p.tag.is_some() {
                        let pos = self.pos_st(token);
                        self.on_error(
                            pos,
                            "MULTIPLE_TAGS",
                            "A node can have at most one tag".into(),
                            false,
                        );
                    }
                    p.tag = Some(*token);
                    start.get_or_insert(token.offset);
                    at_newline = false;
                    has_space = false;
                    req_space = true;
                }
                ty if ty == o.indicator => {
                    // Could here handle preceding comments differently
                    if p.anchor.is_some() || p.tag.is_some() {
                        let pos = self.pos_st(token);
                        self.on_error(
                            pos,
                            "BAD_PROP_ORDER",
                            format!("Anchors and tags must be after the {source} indicator"),
                            false,
                        );
                    }
                    if p.found.is_some() {
                        let pos = self.pos_st(token);
                        self.on_error(
                            pos,
                            "UNEXPECTED_TOKEN",
                            format!("Unexpected {source} in {}", o.flow.unwrap_or("collection")),
                            false,
                        );
                    }
                    p.found = Some(*token);
                    at_newline = matches!(o.indicator, Ty::SeqItemInd | Ty::ExplicitKeyInd);
                    has_space = false;
                }
                Ty::Comma if o.flow.is_some() => {
                    if p.comma.is_some() {
                        let pos = self.pos_st(token);
                        self.on_error(
                            pos,
                            "UNEXPECTED_TOKEN",
                            format!("Unexpected , in {}", o.flow.unwrap_or("")),
                            false,
                        );
                    }
                    p.comma = Some(*token);
                    at_newline = false;
                    has_space = false;
                }
                ty => {
                    let pos = self.pos_st(token);
                    self.on_error(
                        pos,
                        "UNEXPECTED_TOKEN",
                        format!("Unexpected {} token", ty.name()),
                        false,
                    );
                    at_newline = false;
                    has_space = false;
                }
            }
        }
        p.end = tokens.last().map_or(o.offset, |l| l.offset + l.len());
        if req_space
            && let Some(n) = o.next
            && !matches!(n.name, "space" | "newline" | "comma")
            && !(n.name == "scalar" && n.empty_scalar)
        {
            self.on_error(
                [n.offset, n.offset + 1],
                "MISSING_CHAR",
                "Tags and anchors must be separated from the next token by white space".into(),
                false,
            );
        }
        if let Some(t) = tab
            && ((at_newline && t.indent <= o.parent_indent)
                || o.next
                    .is_some_and(|n| n.name == "block-map" || n.name == "block-seq"))
        {
            let pos = self.pos_st(&t);
            self.on_error(
                pos,
                "TAB_AS_INDENT",
                "Tabs are not allowed as indentation".into(),
                false,
            );
        }
        p.start = start.unwrap_or(p.end);
        p
    }

    /// `resolveEnd(end, offset, reqSpace)`: the comment after a node, and where it ends.
    pub fn resolve_end(
        &mut self,
        end: Option<&[St]>,
        mut offset: usize,
        req_space: bool,
    ) -> (String, usize) {
        let mut comment = String::new();
        if let Some(end) = end {
            let mut has_space = false;
            let mut sep = String::new();
            for token in end {
                let source = text(self.b, token.src);
                match token.ty {
                    Ty::Space => has_space = true,
                    Ty::Comment => {
                        if req_space && !has_space {
                            let pos = self.pos_st(token);
                            self.on_error(pos, "MISSING_CHAR", "Comments must be separated from other tokens by white space characters".into(), false);
                        }
                        let cb = if source.len() > 1 { &source[1..] } else { " " };
                        if comment.is_empty() {
                            comment = cb.to_string();
                        } else {
                            comment.push_str(&sep);
                            comment.push_str(cb);
                        }
                        sep.clear();
                    }
                    Ty::Newline => {
                        if !comment.is_empty() {
                            sep.push_str(&source);
                        }
                        has_space = true;
                    }
                    ty => {
                        let pos = self.pos_st(token);
                        self.on_error(
                            pos,
                            "UNEXPECTED_TOKEN",
                            format!("Unexpected {} at node end", ty.name()),
                            false,
                        );
                    }
                }
                offset += token.len();
            }
        }
        (comment, offset)
    }

    /// `composeNode(ctx, token, props)`.
    pub fn compose_node(&mut self, token: &Token, props: &Props) -> Node {
        let mut node = match token {
            Token::FlowScalar { ty: Ty::Alias, .. } => {
                let node = self.compose_alias(token);
                if props.anchor.is_some() || props.tag.is_some() {
                    let pos = self.pos_token(token);
                    self.on_error(
                        pos,
                        "ALIAS_PROPS",
                        "An alias node must not specify any properties".into(),
                        false,
                    );
                }
                Some(node)
            }
            Token::FlowScalar { .. } | Token::BlockScalar { .. } => {
                let mut node = self.compose_scalar(token, props.tag.as_ref());
                if let Some(a) = &props.anchor {
                    node.anchor = Some(text(self.b, (a.src.0 + 1, a.src.1)));
                }
                Some(node)
            }
            Token::BlockMap { .. } | Token::BlockSeq { .. } | Token::Flow { .. } => {
                let mut node = self.compose_collection(token, props);
                if let Some(a) = &props.anchor {
                    node.anchor = Some(text(self.b, (a.src.0 + 1, a.src.1)));
                }
                Some(node)
            }
            other => {
                let message = match other {
                    Token::Error { message, .. } => message.clone(),
                    _ => format!("Unsupported token (type: {})", other.type_name()),
                };
                let pos = self.pos_token(other);
                self.on_error(pos, "UNEXPECTED_TOKEN", message, false);
                None
            }
        };
        let mut node = node
            .take()
            .unwrap_or_else(|| self.compose_empty_node(token.offset(), None, None, props));
        if let Some(a) = &props.anchor
            && node.anchor.as_deref() == Some("")
        {
            let pos = self.pos_st(a);
            self.on_error(
                pos,
                "BAD_ALIAS",
                "Anchor cannot be an empty string".into(),
                false,
            );
        }
        if props.space_before {
            node.space_before = true;
        }
        if !props.comment.is_empty() {
            if matches!(token, Token::FlowScalar { ty: Ty::Scalar, src, .. } if src.0 == src.1) {
                node.comment = Some(props.comment.clone());
            } else {
                node.comment_before = Some(props.comment.clone());
            }
        }
        node
    }

    /// `composeEmptyNode(ctx, offset, before, pos, props)`.
    pub fn compose_empty_node(
        &mut self,
        offset: usize,
        before: Option<&[St]>,
        pos: Option<usize>,
        props: &Props,
    ) -> Node {
        let token = Token::FlowScalar {
            ty: Ty::Scalar,
            offset: empty_scalar_position(offset, before, pos),
            indent: -1,
            src: (0, 0),
            end: None,
        };
        let mut node = self.compose_scalar(&token, props.tag.as_ref());
        if let Some(a) = &props.anchor {
            let name = text(self.b, (a.src.0 + 1, a.src.1));
            if name.is_empty() {
                let pos = self.pos_st(a);
                self.on_error(
                    pos,
                    "BAD_ALIAS",
                    "Anchor cannot be an empty string".into(),
                    false,
                );
            }
            node.anchor = Some(name);
        }
        if props.space_before {
            node.space_before = true;
        }
        if !props.comment.is_empty() {
            node.comment = Some(props.comment.clone());
            if let Some(r) = &mut node.range {
                r[2] = props.end;
            }
        }
        node
    }

    fn compose_alias(&mut self, token: &Token) -> Node {
        let Token::FlowScalar {
            offset, src, end, ..
        } = token
        else {
            unreachable!() // INFALLIBLE: the caller passes an alias token
        };
        let source = text(self.b, (src.0 + 1, src.1));
        let len = src.1 - src.0;
        if source.is_empty() {
            self.on_error(
                [*offset, offset + 1],
                "BAD_ALIAS",
                "Alias cannot be an empty string".into(),
                false,
            );
        }
        if source.ends_with(':') {
            let at = offset + len - 1;
            self.on_error(
                [at, at + 1],
                "BAD_ALIAS",
                "Alias ending in : is ambiguous".into(),
                true,
            );
        }
        let value_end = offset + len;
        let (comment, end_offset) = self.resolve_end(end.as_deref(), value_end, true);
        let mut node = Node::new(Kind::Alias(source));
        node.range = Some([*offset, value_end, end_offset]);
        if !comment.is_empty() {
            node.comment = Some(comment);
        }
        node
    }

    fn compose_collection(&mut self, token: &Token, props: &Props) -> Node {
        let tag_token = props.tag;
        let tag_name = tag_token.and_then(|t| self.tag_name(&t));
        if matches!(token, Token::BlockSeq { .. }) {
            let last_prop = match (props.anchor, tag_token) {
                (Some(a), Some(t)) => Some(if a.offset > t.offset { a } else { t }),
                (a, t) => a.or(t),
            };
            if let Some(lp) = last_prop
                && props
                    .newline_after_prop
                    .is_none_or(|nl| nl.offset < lp.offset)
            {
                let pos = self.pos_st(&lp);
                self.on_error(
                    pos,
                    "MISSING_CHAR",
                    "Missing newline after block sequence props".into(),
                    false,
                );
            }
        }
        let exp_map = match token {
            Token::BlockMap { .. } => true,
            Token::BlockSeq { .. } => false,
            Token::Flow { start, .. } => start.ty == Ty::FlowMapStart,
            _ => false,
        };
        let exp = if exp_map { "map" } else { "seq" };
        let mut known = None;
        let generic = match tag_name.as_deref() {
            None | Some("!") => true,
            Some(n) => (n == MAP && exp_map) || (n == SEQ && !exp_map),
        };
        if let Some(tag_token) = tag_token.filter(|_| !generic) {
            let name = tag_name.clone().unwrap_or_default();
            let tag_pos = self.pos_st(&tag_token);
            let kt_collection = match name.as_str() {
                "tag:yaml.org,2002:set" => Some("map"),
                "tag:yaml.org,2002:omap" | "tag:yaml.org,2002:pairs" => Some("seq"),
                _ => None,
            };
            if KNOWN_COLLECTION.contains(&name.as_str()) && kt_collection == Some(exp) {
                known = Some((name.clone(), tag_pos));
            } else if KNOWN.contains(&name.as_str()) {
                let expects = kt_collection.unwrap_or("scalar");
                self.on_error(
                    tag_pos,
                    "BAD_COLLECTION_TYPE",
                    format!("{name} used for {exp} collection, but expects {expects}"),
                    true,
                );
            } else {
                self.on_error(
                    tag_pos,
                    "TAG_RESOLVE_FAILED",
                    format!("Unresolved tag: {name}"),
                    true,
                );
            }
        }
        let mut coll = match token {
            Token::BlockMap { .. } => self.resolve_block_map(token),
            Token::BlockSeq { .. } => self.resolve_block_seq(token),
            _ => self.resolve_flow_collection(token),
        };
        if let Some((name, pos)) = known {
            self.resolve_known_collection(&name, &coll, pos);
        }
        let coll_tag = if matches!(coll.kind, Kind::Map(_)) {
            MAP
        } else {
            SEQ
        };
        match tag_name {
            Some(n) if n == "!" || n == coll_tag => coll.tag = Some(coll_tag.into()),
            Some(n) => coll.tag = Some(n),
            None => {}
        }
        coll
    }

    /// The !!set, !!omap and !!pairs tags' `resolve`: their errors. toJS builds their values
    /// (document.rs); stringify declines their text.
    fn resolve_known_collection(&mut self, name: &str, coll: &Node, pos: [usize; 2]) {
        let fail = |c: &mut Self, msg: String| c.on_error(pos, "TAG_RESOLVE_FAILED", msg, false);
        match &coll.kind {
            Kind::Map(pairs) if name.ends_with(":set") => {
                let all_null = pairs.iter().all(|p| match &p.value {
                    None => true,
                    Some(v) => {
                        matches!(&v.kind, Kind::Scalar(s) if s.value == Value::Null)
                            && v.comment_before.is_none()
                            && v.comment.is_none()
                            && v.tag.is_none()
                    }
                });
                // The map is a YAMLSet from the start (the tag's nodeClass), valid or not.
                if !all_null {
                    fail(self, "Set items must all have null values".into());
                }
            }
            Kind::Seq(items) => {
                let mut seen: Vec<&Value> = Vec::new();
                for item in items {
                    let key = match &item.kind {
                        Kind::Map(pairs) => {
                            if pairs.len() > 1 {
                                fail(
                                    self,
                                    "Each pair must have its own sequence indicator".into(),
                                );
                            }
                            pairs.first().map(|p| &p.key)
                        }
                        _ => Some(item),
                    };
                    if name.ends_with(":omap") {
                        if let Some(Kind::Scalar(s)) = key.map(|k| &k.kind)
                            // A Date or a Buffer is an object: `includes` never finds it.
                            && !matches!(s.value, Value::Date(_) | Value::Bytes(_))
                        {
                            if seen.iter().any(|v| js_eq(v, &s.value)) {
                                let shown = match &s.value {
                                    Value::Null => "null".to_string(),
                                    Value::Bool(b) => b.to_string(),
                                    Value::Num(n) => crate::document::js_number(*n),
                                    Value::Str(u) => String::from_utf16_lossy(u),
                                    Value::Date(_) | Value::Bytes(_) => unreachable!(), // INFALLIBLE: the test above leaves them out
                                };
                                fail(
                                    self,
                                    format!(
                                        "Ordered maps must not include duplicate keys: {shown}"
                                    ),
                                );
                            } else {
                                seen.push(&s.value);
                            }
                        } else if key.is_none() {
                            // an empty map item's key is a null scalar
                            if seen.iter().any(|v| **v == Value::Null) {
                                fail(
                                    self,
                                    "Ordered maps must not include duplicate keys: null".into(),
                                );
                            } else {
                                seen.push(&Value::Null);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn resolve_block_map(&mut self, bm: &Token) -> Node {
        let Token::BlockMap {
            offset: bm_offset,
            indent: bm_indent,
            items,
        } = bm
        else {
            unreachable!() // INFALLIBLE: the caller passes a block map token
        };
        let mut pairs: Vec<Pair> = Vec::new();
        let mut map_comment: Option<String> = None;
        self.at_root = false;
        let mut offset = *bm_offset;
        let mut comment_end: Option<usize> = None;
        for coll_item in items {
            let (start, key, sep, value) = (
                &coll_item.start,
                coll_item.key.as_deref(),
                coll_item.sep.as_ref(),
                coll_item.value.as_deref(),
            );
            // key properties
            let key_props = self.resolve_props(
                start,
                PropsOpts {
                    flow: None,
                    indicator: Ty::ExplicitKeyInd,
                    next: next_of(key, sep),
                    offset,
                    parent_indent: *bm_indent,
                    start_on_newline: true,
                },
            );
            let implicit_key = key_props.found.is_none();
            if implicit_key {
                if let Some(key) = key {
                    if matches!(key, Token::BlockSeq { .. }) {
                        self.on_error(
                            [offset, offset + 1],
                            "BLOCK_AS_IMPLICIT_KEY",
                            "A block sequence may not be used as an implicit map key".into(),
                            false,
                        );
                    } else if key.indent().is_some_and(|i| i != *bm_indent) {
                        self.on_error(
                            [offset, offset + 1],
                            "BAD_INDENT",
                            "All mapping items must start at the same column".into(),
                            false,
                        );
                    }
                }
                if key_props.anchor.is_none() && key_props.tag.is_none() && sep.is_none() {
                    comment_end = Some(key_props.end);
                    if !key_props.comment.is_empty() {
                        add_comment(&mut map_comment, &key_props.comment);
                    }
                    continue;
                }
                if key_props.newline_after_prop.is_some() || contains_newline(self.b, key) {
                    let pos = match key {
                        Some(k) => self.pos_token(k),
                        None => self.pos_st(start.last().unwrap()), // INFALLIBLE: a newline after a prop means start holds that prop
                    };
                    self.on_error(
                        pos,
                        "MULTILINE_IMPLICIT_KEY",
                        "Implicit keys need to be on a single line".into(),
                        false,
                    );
                }
            } else if key_props.found.is_some_and(|f| f.indent != *bm_indent) {
                self.on_error(
                    [offset, offset + 1],
                    "BAD_INDENT",
                    "All mapping items must start at the same column".into(),
                    false,
                );
            }
            // key value
            self.at_key = true;
            let key_start = key_props.end;
            let key_node = match key {
                Some(k) => self.compose_node(k, &key_props),
                None => self.compose_empty_node(key_start, Some(start), None, &key_props),
            };
            self.at_key = false;
            if map_includes(&pairs, &key_node, self.merges()) {
                self.on_error(
                    [key_start, key_start + 1],
                    "DUPLICATE_KEY",
                    "Map keys must be unique".into(),
                    false,
                );
            }
            // value properties
            let value_props = self.resolve_props(
                sep.map_or(&[][..], |s| s),
                PropsOpts {
                    flow: None,
                    indicator: Ty::MapValueInd,
                    next: value.map(Next::of_token),
                    offset: key_node.range()[2],
                    parent_indent: *bm_indent,
                    start_on_newline: key.is_none_or(|k| matches!(k, Token::BlockScalar { .. })),
                },
            );
            offset = value_props.end;
            if let Some(found) = value_props.found {
                if implicit_key {
                    if matches!(value, Some(Token::BlockMap { .. })) && !value_props.has_newline {
                        self.on_error(
                            [offset, offset + 1],
                            "BLOCK_AS_IMPLICIT_KEY",
                            "Nested mappings are not allowed in compact mappings".into(),
                            false,
                        );
                    }
                    if key_props.start + 1024 < found.offset {
                        let r = key_node.range();
                        self.on_error(
                            [r[0], r[1]],
                            "KEY_OVER_1024_CHARS",
                            "The : indicator must be at most 1024 chars after the start of an implicit block mapping key".into(),
                            false,
                        );
                    }
                }
                // value value
                let value_node = match value {
                    Some(v) => self.compose_node(v, &value_props),
                    None => {
                        self.compose_empty_node(offset, sep.map(|s| &s[..]), None, &value_props)
                    }
                };
                offset = value_node.range()[2];
                pairs.push(Pair {
                    key: key_node,
                    value: Some(value_node),
                });
            } else {
                // key with no value
                let mut key_node = key_node;
                if implicit_key {
                    let r = key_node.range();
                    self.on_error(
                        [r[0], r[1]],
                        "MISSING_CHAR",
                        "Implicit map keys need to be followed by map values".into(),
                        false,
                    );
                }
                if !value_props.comment.is_empty() {
                    add_comment(&mut key_node.comment, &value_props.comment);
                }
                pairs.push(Pair {
                    key: key_node,
                    value: None,
                });
            }
        }
        if let Some(ce) = comment_end
            && ce < offset
        {
            self.on_error(
                [ce, ce + 1],
                "IMPOSSIBLE",
                "Map comment with trailing content".into(),
                false,
            );
        }
        let mut map = Node::new(Kind::Map(pairs));
        map.comment = map_comment;
        map.range = Some([*bm_offset, offset, comment_end.unwrap_or(offset)]);
        map
    }

    fn resolve_block_seq(&mut self, bs: &Token) -> Node {
        let Token::BlockSeq {
            offset: bs_offset,
            indent: bs_indent,
            items,
        } = bs
        else {
            unreachable!() // INFALLIBLE: the caller passes a block sequence token
        };
        let mut nodes = Vec::new();
        let mut seq_comment = None;
        self.at_root = false;
        self.at_key = false;
        let mut offset = *bs_offset;
        let mut comment_end = None;
        for item in items {
            let value = item.value.as_deref();
            let props = self.resolve_props(
                &item.start,
                PropsOpts {
                    flow: None,
                    indicator: Ty::SeqItemInd,
                    next: value.map(Next::of_token),
                    offset,
                    parent_indent: *bs_indent,
                    start_on_newline: true,
                },
            );
            if props.found.is_none() {
                if props.anchor.is_some() || props.tag.is_some() || value.is_some() {
                    if matches!(value, Some(Token::BlockSeq { .. })) {
                        self.on_error(
                            [props.end, props.end + 1],
                            "BAD_INDENT",
                            "All sequence items must start at the same column".into(),
                            false,
                        );
                    } else {
                        self.on_error(
                            [offset, offset + 1],
                            "MISSING_CHAR",
                            "Sequence item without - indicator".into(),
                            false,
                        );
                    }
                } else {
                    comment_end = Some(props.end);
                    if !props.comment.is_empty() {
                        seq_comment = Some(props.comment.clone());
                    }
                    continue;
                }
            }
            let node = match value {
                Some(v) => self.compose_node(v, &props),
                None => self.compose_empty_node(props.end, Some(&item.start), None, &props),
            };
            offset = node.range()[2];
            nodes.push(node);
        }
        let mut seq = Node::new(Kind::Seq(nodes));
        seq.comment = seq_comment;
        seq.range = Some([*bs_offset, offset, comment_end.unwrap_or(offset)]);
        seq
    }

    fn resolve_flow_collection(&mut self, fc: &Token) -> Node {
        let Token::Flow {
            offset: fc_offset,
            indent: fc_indent,
            start: fc_start,
            items,
            end: fc_end,
        } = fc
        else {
            unreachable!() // INFALLIBLE: the caller passes a flow collection token
        };
        let is_map = fc_start.ty == Ty::FlowMapStart;
        let fc_name = if is_map { "flow map" } else { "flow sequence" };
        let mut pairs: Vec<Pair> = Vec::new();
        let mut nodes: Vec<Node> = Vec::new();
        let mut coll_comment: Option<String> = None;
        let at_root = self.at_root;
        self.at_root = false;
        self.at_key = false;
        let mut offset = fc_offset + fc_start.len();
        let block_msg = "Block collections are not allowed within flow collections";
        let is_block =
            |t: Option<&Token>| matches!(t, Some(Token::BlockMap { .. } | Token::BlockSeq { .. }));
        for (i, coll_item) in items.iter().enumerate() {
            let (start, key, sep, value) = (
                &coll_item.start,
                coll_item.key.as_deref(),
                coll_item.sep.as_ref(),
                coll_item.value.as_deref(),
            );
            let mut props = self.resolve_props(
                start,
                PropsOpts {
                    flow: Some(fc_name),
                    indicator: Ty::ExplicitKeyInd,
                    next: next_of(key, sep),
                    offset,
                    parent_indent: *fc_indent,
                    start_on_newline: false,
                },
            );
            if props.found.is_none() {
                if props.anchor.is_none() && props.tag.is_none() && sep.is_none() && value.is_none()
                {
                    if let Some(comma) = props.comma.filter(|_| i == 0) {
                        let pos = self.pos_st(&comma);
                        self.on_error(
                            pos,
                            "UNEXPECTED_TOKEN",
                            format!("Unexpected , in {fc_name}"),
                            false,
                        );
                    } else if i + 1 < items.len() {
                        self.on_error(
                            [props.start, props.start + 1],
                            "UNEXPECTED_TOKEN",
                            format!("Unexpected empty item in {fc_name}"),
                            false,
                        );
                    }
                    if !props.comment.is_empty() {
                        add_comment(&mut coll_comment, &props.comment);
                    }
                    offset = props.end;
                    continue;
                }
                if !is_map && contains_newline(self.b, key) {
                    let pos = self.pos_token(key.unwrap()); // INFALLIBLE: contains_newline is false for no key
                    self.on_error(
                        pos,
                        "MULTILINE_IMPLICIT_KEY",
                        "Implicit keys of flow sequence pairs need to be on a single line".into(),
                        false,
                    );
                }
            }
            if i == 0 {
                if let Some(comma) = props.comma {
                    let pos = self.pos_st(&comma);
                    self.on_error(
                        pos,
                        "UNEXPECTED_TOKEN",
                        format!("Unexpected , in {fc_name}"),
                        false,
                    );
                }
            } else {
                if props.comma.is_none() {
                    self.on_error(
                        [props.start, props.start + 1],
                        "MISSING_CHAR",
                        format!("Missing , between {fc_name} items"),
                        false,
                    );
                }
                if !props.comment.is_empty() {
                    let mut prev_item_comment = String::new();
                    for st in start {
                        match st.ty {
                            Ty::Comma | Ty::Space => {}
                            Ty::Comment => {
                                prev_item_comment = text(self.b, (st.src.0 + 1, st.src.1));
                                break;
                            }
                            _ => break,
                        }
                    }
                    if !prev_item_comment.is_empty() {
                        let prev: Option<&mut Node> = if is_map {
                            pairs.last_mut().map(|p| match &mut p.value {
                                Some(v) => v,
                                None => &mut p.key,
                            })
                        } else {
                            nodes.last_mut()
                        };
                        if let Some(prev) = prev {
                            add_comment(&mut prev.comment, &prev_item_comment);
                        }
                        let units: Vec<u16> = props.comment.encode_utf16().collect();
                        let skip = (prev_item_comment.encode_utf16().count() + 1).min(units.len());
                        props.comment = String::from_utf16_lossy(&units[skip..]);
                    }
                }
            }
            if !is_map && sep.is_none() && props.found.is_none() {
                // item is a value in a seq
                // → key & sep are empty, start does not include ? or :
                let value_node = match value {
                    Some(v) => self.compose_node(v, &props),
                    None => self.compose_empty_node(props.end, None, None, &props),
                };
                offset = value_node.range()[2];
                if is_block(value) {
                    let r = value_node.range();
                    self.on_error([r[0], r[1]], "BLOCK_IN_FLOW", block_msg.into(), false);
                }
                nodes.push(value_node);
            } else {
                // item is a key+value pair
                // key value
                self.at_key = true;
                let key_start = props.end;
                let key_node = match key {
                    Some(k) => self.compose_node(k, &props),
                    None => self.compose_empty_node(key_start, Some(start), None, &props),
                };
                if is_block(key) {
                    let r = key_node.range();
                    self.on_error([r[0], r[1]], "BLOCK_IN_FLOW", block_msg.into(), false);
                }
                self.at_key = false;
                // value properties
                let value_props = self.resolve_props(
                    sep.map_or(&[][..], |s| s),
                    PropsOpts {
                        flow: Some(fc_name),
                        indicator: Ty::MapValueInd,
                        next: value.map(Next::of_token),
                        offset: key_node.range()[2],
                        parent_indent: *fc_indent,
                        start_on_newline: false,
                    },
                );
                if let Some(found) = value_props.found {
                    if !is_map && props.found.is_none() {
                        if let Some(sep) = sep {
                            for st in sep {
                                if st.offset == found.offset && st.ty == found.ty {
                                    break;
                                }
                                if st.ty == Ty::Newline {
                                    let pos = self.pos_st(st);
                                    self.on_error(pos, "MULTILINE_IMPLICIT_KEY", "Implicit keys of flow sequence pairs need to be on a single line".into(), false);
                                    break;
                                }
                            }
                        }
                        if props.start + 1024 < found.offset {
                            let pos = self.pos_st(&found);
                            self.on_error(
                                pos,
                                "KEY_OVER_1024_CHARS",
                                "The : indicator must be at most 1024 chars after the start of an implicit flow sequence key".into(),
                                false,
                            );
                        }
                    }
                } else if let Some(v) = value {
                    let starts_colon = v
                        .src()
                        .is_some_and(|(s, e)| s < e && self.b[s] == u16::from(b':'));
                    if starts_colon {
                        let pos = self.pos_token(v);
                        self.on_error(
                            pos,
                            "MISSING_CHAR",
                            format!("Missing space after : in {fc_name}"),
                            false,
                        );
                    } else {
                        let at = value_props.start;
                        self.on_error(
                            [at, at + 1],
                            "MISSING_CHAR",
                            format!("Missing , or : between {fc_name} items"),
                            false,
                        );
                    }
                }
                // value value
                let value_node = match value {
                    Some(v) => Some(self.compose_node(v, &value_props)),
                    None if value_props.found.is_some() => Some(self.compose_empty_node(
                        value_props.end,
                        sep.map(|s| &s[..]),
                        None,
                        &value_props,
                    )),
                    None => None,
                };
                let mut key_node = key_node;
                if let Some(vn) = &value_node {
                    if is_block(value) {
                        let r = vn.range();
                        self.on_error([r[0], r[1]], "BLOCK_IN_FLOW", block_msg.into(), false);
                    }
                } else if !value_props.comment.is_empty() {
                    add_comment(&mut key_node.comment, &value_props.comment);
                }
                offset = match &value_node {
                    Some(v) => v.range()[2],
                    None => value_props.end,
                };
                if is_map {
                    if map_includes(&pairs, &key_node, self.merges()) {
                        self.on_error(
                            [key_start, key_start + 1],
                            "DUPLICATE_KEY",
                            "Map keys must be unique".into(),
                            false,
                        );
                    }
                    pairs.push(Pair {
                        key: key_node,
                        value: value_node,
                    });
                } else {
                    let end_range = value_node.as_ref().unwrap_or(&key_node).range();
                    let kr = key_node.range();
                    let mut map = Node::new(Kind::Map(vec![Pair {
                        key: key_node,
                        value: value_node,
                    }]));
                    map.flow = Some(true);
                    map.range = Some([kr[0], end_range[1], end_range[2]]);
                    nodes.push(map);
                }
            }
        }
        let expected_end = if is_map {
            u16::from(b'}')
        } else {
            u16::from(b']')
        };
        let mut ee: Vec<St> = fc_end.get(1..).map(<[St]>::to_vec).unwrap_or_default();
        let ce = fc_end.first();
        let mut ce_pos = offset;
        if ce.is_some_and(|ce| ce.len() == 1 && self.b[ce.src.0] == expected_end) {
            let ce = ce.unwrap(); // INFALLIBLE: is_some_and just checked it
            ce_pos = ce.offset + ce.len();
        } else {
            let name = if is_map { "Flow map" } else { "Flow sequence" };
            let end_char = if is_map { '}' } else { ']' };
            let msg = if at_root {
                format!("{name} must end with a {end_char}")
            } else {
                format!(
                    "{name} in block collection must be sufficiently indented and end with a {end_char}"
                )
            };
            self.on_error(
                [offset, offset + 1],
                if at_root {
                    "MISSING_CHAR"
                } else {
                    "BAD_INDENT"
                },
                msg,
                false,
            );
            if let Some(ce) = ce
                && ce.len() != 1
            {
                ee.insert(0, *ce);
            }
        }
        let range = if !ee.is_empty() {
            let (comment, end_offset) = self.resolve_end(Some(&ee), ce_pos, true);
            if !comment.is_empty() {
                add_comment(&mut coll_comment, &comment);
            }
            [*fc_offset, ce_pos, end_offset]
        } else {
            [*fc_offset, ce_pos, ce_pos]
        };
        let mut coll = Node::new(if is_map {
            Kind::Map(pairs)
        } else {
            Kind::Seq(nodes)
        });
        coll.flow = Some(true);
        coll.comment = coll_comment;
        coll.range = Some(range);
        coll
    }
}

/// `JSON.stringify(source)` of a lexeme.
fn js_quote(units: &[u16]) -> String {
    let mut out = String::from("\"");
    for ch in char::decode_utf16(units.iter().copied()) {
        match ch {
            Ok('"') => out.push_str("\\\""),
            Ok('\\') => out.push_str("\\\\"),
            Ok('\n') => out.push_str("\\n"),
            Ok('\r') => out.push_str("\\r"),
            Ok('\t') => out.push_str("\\t"),
            Ok('\u{8}') => out.push_str("\\b"),
            Ok('\u{c}') => out.push_str("\\f"),
            Ok(c) if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            Ok(c) => out.push(c),
            Err(e) => out.push_str(&format!("\\u{:04x}", e.unpaired_surrogate())),
        }
    }
    out.push('"');
    out
}

/// `emptyScalarPosition(offset, before, pos)`.
fn empty_scalar_position(mut offset: usize, before: Option<&[St]>, pos: Option<usize>) -> usize {
    let Some(before) = before else { return offset };
    let pos = pos.unwrap_or(before.len());
    let mut i = pos as isize - 1;
    while i >= 0 {
        let st = &before[i as usize];
        if matches!(st.ty, Ty::Space | Ty::Comment | Ty::Newline) {
            offset = offset.wrapping_sub(st.len());
            i -= 1;
            continue;
        }
        // Technically, an empty scalar is immediately after the last non-empty
        // node, but it's more useful to place it after any whitespace.
        let mut j = i as usize + 1;
        while let Some(st) = before.get(j).filter(|st| st.ty == Ty::Space) {
            offset += st.len();
            j += 1;
        }
        break;
    }
    offset
}

/// `containsNewline(key)`.
fn contains_newline(b: &[u16], key: Option<&Token>) -> bool {
    let Some(key) = key else { return false };
    match key {
        Token::FlowScalar { src, end, .. } => {
            b[src.0..src.1].contains(&u16::from(b'\n'))
                || end
                    .as_ref()
                    .is_some_and(|e| e.iter().any(|st| st.ty == Ty::Newline))
        }
        Token::Flow { items, .. } => items.iter().any(|it| {
            it.start.iter().any(|st| st.ty == Ty::Newline)
                || it
                    .sep
                    .as_ref()
                    .is_some_and(|s| s.iter().any(|st| st.ty == Ty::Newline))
                || contains_newline(b, it.key.as_deref())
                || contains_newline(b, it.value.as_deref())
        }),
        _ => true,
    }
}

/// JS `a === b` of two scalar values.
fn js_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => x == y,
        (x, y) => x == y,
    }
}

/// `mapIncludes(ctx, items, search)` with unique keys: equal scalar values. With `merges` (the
/// yaml-1.1 schema) an untagged plain `<<` is merge.js's Symbol, new each time, equal to none.
fn map_includes(items: &[Pair], search: &Node, merges: bool) -> bool {
    let symbol = |n: &Node| {
        merges
            && n.tag.is_none()
            && matches!(&n.kind, Kind::Scalar(s) if s.ty == Some(crate::nodes::ScalarType::Plain)
                && matches!(&s.value, Value::Str(u) if *u == [u16::from(b'<'), u16::from(b'<')]))
    };
    let Kind::Scalar(s) = &search.kind else {
        return false;
    };
    if symbol(search) {
        return false;
    }
    items
        .iter()
        .filter(|p| !symbol(&p.key))
        .any(|p| match &p.key.kind {
            Kind::Scalar(k) => match (&k.value, &s.value) {
                (Value::Num(a), Value::Num(b)) => a == b,
                (a, b) => a == b,
            },
            _ => false,
        })
}
