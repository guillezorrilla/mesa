//! parse/cst.ts: the token types the lexer emits and the parser builds its tree from.

#![forbid(unsafe_code)]

/// The lexer's control characters; the buffer keeps them past the input, so every token is a range.
pub const DOCUMENT: u16 = 0x02;
pub const FLOW_END: u16 = 0x18;
pub const SCALAR: u16 = 0x1f;
pub const BOM: u16 = 0xfeff;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ty {
    ByteOrderMark,
    DocMode,
    FlowErrorEnd,
    Scalar,
    DocStart,
    DocEnd,
    Newline,
    SeqItemInd,
    ExplicitKeyInd,
    MapValueInd,
    FlowMapStart,
    FlowMapEnd,
    FlowSeqStart,
    FlowSeqEnd,
    Comma,
    Space,
    Comment,
    DirectiveLine,
    Directive,
    Alias,
    Anchor,
    Tag,
    SingleQuotedScalar,
    DoubleQuotedScalar,
    BlockScalarHeader,
}

impl Ty {
    pub fn name(self) -> &'static str {
        match self {
            Ty::ByteOrderMark => "byte-order-mark",
            Ty::DocMode => "doc-mode",
            Ty::FlowErrorEnd => "flow-error-end",
            Ty::Scalar => "scalar",
            Ty::DocStart => "doc-start",
            Ty::DocEnd => "doc-end",
            Ty::Newline => "newline",
            Ty::SeqItemInd => "seq-item-ind",
            Ty::ExplicitKeyInd => "explicit-key-ind",
            Ty::MapValueInd => "map-value-ind",
            Ty::FlowMapStart => "flow-map-start",
            Ty::FlowMapEnd => "flow-map-end",
            Ty::FlowSeqStart => "flow-seq-start",
            Ty::FlowSeqEnd => "flow-seq-end",
            Ty::Comma => "comma",
            Ty::Space => "space",
            Ty::Comment => "comment",
            Ty::DirectiveLine => "directive-line",
            Ty::Directive => "directive",
            Ty::Alias => "alias",
            Ty::Anchor => "anchor",
            Ty::Tag => "tag",
            Ty::SingleQuotedScalar => "single-quoted-scalar",
            Ty::DoubleQuotedScalar => "double-quoted-scalar",
            Ty::BlockScalarHeader => "block-scalar-header",
        }
    }
}

/// `tokenType(source)`; `None` for a lexeme that is not a YAML token.
pub fn token_type(s: &[u16]) -> Option<Ty> {
    const fn c(ch: char) -> u16 {
        ch as u16
    }
    match s {
        [BOM] => return Some(Ty::ByteOrderMark),
        [DOCUMENT] => return Some(Ty::DocMode),
        [FLOW_END] => return Some(Ty::FlowErrorEnd),
        [SCALAR] => return Some(Ty::Scalar),
        [a, b, d] if *a == *b && *b == *d && *a == c('-') => return Some(Ty::DocStart),
        [a, b, d] if *a == *b && *b == *d && *a == c('.') => return Some(Ty::DocEnd),
        [] => return Some(Ty::Newline),
        [x] if *x == c('\n') => return Some(Ty::Newline),
        [r, n] if *r == c('\r') && *n == c('\n') => return Some(Ty::Newline),
        [x] => {
            let t = match char::from_u32(u32::from(*x)) {
                Some('-') => Some(Ty::SeqItemInd),
                Some('?') => Some(Ty::ExplicitKeyInd),
                Some(':') => Some(Ty::MapValueInd),
                Some('{') => Some(Ty::FlowMapStart),
                Some('}') => Some(Ty::FlowMapEnd),
                Some('[') => Some(Ty::FlowSeqStart),
                Some(']') => Some(Ty::FlowSeqEnd),
                Some(',') => Some(Ty::Comma),
                _ => None,
            };
            if t.is_some() {
                return t;
            }
        }
        _ => {}
    }
    Some(match char::from_u32(u32::from(s[0]))? {
        ' ' | '\t' => Ty::Space,
        '#' => Ty::Comment,
        '%' => Ty::DirectiveLine,
        '*' => Ty::Alias,
        '&' => Ty::Anchor,
        '!' => Ty::Tag,
        '\'' => Ty::SingleQuotedScalar,
        '"' => Ty::DoubleQuotedScalar,
        '|' | '>' => Ty::BlockScalarHeader,
        _ => return None,
    })
}

/// A source token: its type, offset, indent and its text as a range of the lexer's buffer.
#[derive(Clone, Copy, Debug)]
pub struct St {
    pub ty: Ty,
    pub offset: usize,
    pub indent: i64,
    pub src: (usize, usize),
}

impl St {
    pub fn len(&self) -> usize {
        self.src.1 - self.src.0
    }
}

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub start: Vec<St>,
    pub key: Option<Box<Token>>,
    pub sep: Option<Vec<St>>,
    pub value: Option<Box<Token>>,
    pub explicit_key: bool,
}

impl Item {
    pub fn start(start: Vec<St>) -> Item {
        Item {
            start,
            ..Item::default()
        }
    }
}

#[derive(Clone, Debug)]
pub enum Token {
    /// A token kept as the lexer gave it: space, comment, newline, directive, byte order mark.
    Src(St),
    /// alias, scalar, single-quoted-scalar or double-quoted-scalar.
    FlowScalar {
        ty: Ty,
        offset: usize,
        indent: i64,
        src: (usize, usize),
        end: Option<Vec<St>>,
    },
    BlockScalar {
        offset: usize,
        indent: i64,
        props: Vec<Token>,
        src: (usize, usize),
    },
    BlockMap {
        offset: usize,
        indent: i64,
        items: Vec<Item>,
    },
    BlockSeq {
        offset: usize,
        indent: i64,
        items: Vec<Item>,
    },
    Flow {
        offset: usize,
        indent: i64,
        start: St,
        items: Vec<Item>,
        end: Vec<St>,
    },
    Document {
        offset: usize,
        start: Vec<St>,
        value: Option<Box<Token>>,
        end: Option<Vec<St>>,
    },
    DocEnd {
        offset: usize,
        src: (usize, usize),
        end: Option<Vec<St>>,
    },
    Error {
        offset: usize,
        message: String,
        src: (usize, usize),
    },
}

impl Token {
    pub fn offset(&self) -> usize {
        match self {
            Token::Src(st) => st.offset,
            Token::FlowScalar { offset, .. }
            | Token::BlockScalar { offset, .. }
            | Token::BlockMap { offset, .. }
            | Token::BlockSeq { offset, .. }
            | Token::Flow { offset, .. }
            | Token::Document { offset, .. }
            | Token::DocEnd { offset, .. }
            | Token::Error { offset, .. } => *offset,
        }
    }

    /// `'indent' in token ? token.indent : undefined`.
    pub fn indent(&self) -> Option<i64> {
        match self {
            Token::Src(st) => Some(st.indent),
            Token::FlowScalar { indent, .. }
            | Token::BlockScalar { indent, .. }
            | Token::BlockMap { indent, .. }
            | Token::BlockSeq { indent, .. }
            | Token::Flow { indent, .. } => Some(*indent),
            _ => None,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Token::Src(st) => st.ty.name(),
            Token::FlowScalar { ty, .. } => ty.name(),
            Token::BlockScalar { .. } => "block-scalar",
            Token::BlockMap { .. } => "block-map",
            Token::BlockSeq { .. } => "block-seq",
            Token::Flow { .. } => "flow-collection",
            Token::Document { .. } => "document",
            Token::DocEnd { .. } => "doc-end",
            Token::Error { .. } => "error",
        }
    }

    /// `Array.isArray(token.end) ? token.end : undefined`.
    pub fn end_list(&mut self) -> Option<&mut Vec<St>> {
        match self {
            Token::FlowScalar { end: Some(end), .. } | Token::Flow { end, .. } => Some(end),
            _ => None,
        }
    }

    /// `isFlowToken(token)`.
    pub fn is_flow(&self) -> bool {
        matches!(self, Token::FlowScalar { .. } | Token::Flow { .. })
    }

    /// The token's `source`, for those that have one.
    pub fn src(&self) -> Option<(usize, usize)> {
        match self {
            Token::Src(st) => Some(st.src),
            Token::FlowScalar { src, .. }
            | Token::BlockScalar { src, .. }
            | Token::DocEnd { src, .. }
            | Token::Error { src, .. } => Some(*src),
            _ => None,
        }
    }
}

pub fn includes(list: &[St], ty: Ty) -> bool {
    list.iter().any(|st| st.ty == ty)
}
