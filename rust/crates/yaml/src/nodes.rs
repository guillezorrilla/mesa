//! nodes/: the document's nodes (Scalar, Alias, YAMLMap, YAMLSeq, Pair) as composed or created.

#![forbid(unsafe_code)]

/// A JS string: UTF-16, as in JS, so a lone surrogate from a double-quoted escape survives.
pub type U16 = Vec<u16>;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(U16),
    /// A !!timestamp's Date, by its time value.
    Date(f64),
    /// A !!binary's Buffer.
    Bytes(Vec<u8>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScalarType {
    Plain,
    QuoteDouble,
    QuoteSingle,
    BlockLiteral,
    BlockFolded,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Oct,
    Hex,
    Exp,
}

#[derive(Clone, Debug)]
pub struct Scalar {
    pub value: Value,
    /// The text the value was resolved from (`scalar.source`).
    pub source: Option<U16>,
    pub ty: Option<ScalarType>,
    pub format: Option<Format>,
    pub min_fraction_digits: Option<usize>,
}

impl Scalar {
    pub fn new(value: Value) -> Scalar {
        Scalar {
            value,
            source: None,
            ty: None,
            format: None,
            min_fraction_digits: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Kind {
    Scalar(Scalar),
    Alias(String),
    Map(Vec<Pair>),
    Seq(Vec<Node>),
}

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: Kind,
    /// A map's or a sequence's flow style: `None` where yaml leaves `flow` unset.
    pub flow: Option<bool>,
    pub tag: Option<String>,
    pub anchor: Option<String>,
    pub comment: Option<String>,
    pub comment_before: Option<String>,
    pub space_before: bool,
    pub range: Option<[usize; 3]>,
    /// A plain JS value `setIn` stored as it was given, not as a node: yaml makes a node of it
    /// only as it writes it, and some of stringifyPair's choices tell the two apart.
    pub raw: bool,
    /// A slot `seq.set` skipped past (a sparse array's empty one): written as null, read as
    /// undefined. It is also `raw`.
    pub hole: bool,
}

impl Node {
    pub fn new(kind: Kind) -> Node {
        Node {
            kind,
            flow: None,
            tag: None,
            anchor: None,
            comment: None,
            comment_before: None,
            space_before: false,
            range: None,
            raw: false,
            hole: false,
        }
    }

    pub fn scalar(value: Value) -> Node {
        Node::new(Kind::Scalar(Scalar::new(value)))
    }

    pub fn range(&self) -> [usize; 3] {
        self.range.unwrap_or([0, 0, 0])
    }

    pub fn is_collection(&self) -> bool {
        matches!(self.kind, Kind::Map(_) | Kind::Seq(_))
    }

    /// yaml's `isCollection`: a collection node, not a plain value.
    pub fn is_collection_node(&self) -> bool {
        !self.raw && self.is_collection()
    }

    /// yaml's `isScalar`.
    pub fn is_scalar_node(&self) -> bool {
        !self.raw && matches!(self.kind, Kind::Scalar(_))
    }
}

#[derive(Clone, Debug)]
pub struct Pair {
    pub key: Node,
    pub value: Option<Node>,
}

/// `comment += '\n' + more`, or `comment = more`.
pub fn add_comment(slot: &mut Option<String>, more: &str) {
    match slot {
        Some(c) if !c.is_empty() => {
            c.push('\n');
            c.push_str(more);
        }
        _ => *slot = Some(more.to_string()),
    }
}
