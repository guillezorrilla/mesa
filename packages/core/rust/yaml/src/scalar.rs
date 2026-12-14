//! compose/compose-scalar.ts, resolve-flow-scalar.ts and resolve-block-scalar.ts, with the core
//! schema's scalar tags (schema/core, schema/common): a scalar token to its value.

#![forbid(unsafe_code)]

use crate::compose::Composer;
use crate::cst::{St, Token, Ty};
use crate::nodes::{Format, Node, Scalar, ScalarType, U16, Value};

pub const STR: &str = "tag:yaml.org,2002:str";
const NULL: &str = "tag:yaml.org,2002:null";
const BOOL: &str = "tag:yaml.org,2002:bool";
const INT: &str = "tag:yaml.org,2002:int";
const FLOAT: &str = "tag:yaml.org,2002:float";
/// The tags yaml knows but the core schema leaves out: a node with one is not ported.
pub const KNOWN: [&str; 6] = [
    "tag:yaml.org,2002:binary",
    "tag:yaml.org,2002:merge",
    "tag:yaml.org,2002:omap",
    "tag:yaml.org,2002:pairs",
    "tag:yaml.org,2002:set",
    "tag:yaml.org,2002:timestamp",
];
pub const KNOWN_COLLECTION: [&str; 3] = [
    "tag:yaml.org,2002:omap",
    "tag:yaml.org,2002:pairs",
    "tag:yaml.org,2002:set",
];

const fn c(ch: char) -> u16 {
    ch as u16
}

/// The core schema's scalar tags, in the schema's order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tag {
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

const DEFAULT_TESTED: [Tag; 8] = [
    Tag::Null,
    Tag::Bool,
    Tag::IntOct,
    Tag::Int,
    Tag::IntHex,
    Tag::FloatNaN,
    Tag::FloatExp,
    Tag::Float,
];

/// Whether a default tag other than text reads `s` back: plainString's actualString test.
pub(crate) fn reads_as_other(s: &str) -> bool {
    DEFAULT_TESTED.iter().any(|t| t.test(s))
}

/// The null tag's (`"null"`) or the bool tag's test, as their stringify checks a source.
pub(crate) fn tests_as(src: &[u16], tag: &str) -> bool {
    let s = String::from_utf16_lossy(src);
    if tag == "null" {
        Tag::Null.test(&s)
    } else {
        Tag::Bool.test(&s)
    }
}

impl Tag {
    fn name(self) -> &'static str {
        match self {
            Tag::Str => STR,
            Tag::Null => NULL,
            Tag::Bool => BOOL,
            Tag::IntOct | Tag::Int | Tag::IntHex => INT,
            Tag::FloatNaN | Tag::FloatExp | Tag::Float => FLOAT,
        }
    }

    fn test(self, s: &str) -> bool {
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let signed = |s: &str| s.strip_prefix(['-', '+']).unwrap_or(s).to_string();
        match self {
            Tag::Str => false,
            Tag::Null => matches!(s, "" | "~" | "null" | "Null" | "NULL"),
            Tag::Bool => matches!(s, "true" | "True" | "TRUE" | "false" | "False" | "FALSE"),
            Tag::IntOct => s
                .strip_prefix("0o")
                .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| (b'0'..=b'7').contains(&b))),
            Tag::Int => digits(&signed(s)),
            Tag::IntHex => s
                .strip_prefix("0x")
                .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_hexdigit())),
            Tag::FloatNaN => {
                matches!(s, ".nan" | ".NaN" | ".NAN")
                    || matches!(signed(s).as_str(), ".inf" | ".Inf" | ".INF")
            }
            Tag::FloatExp => {
                let t = signed(s);
                let Some(e) = t.find(['e', 'E']) else {
                    return false;
                };
                let (m, x) = (&t[..e], &t[e + 1..]);
                mantissa(m, true) && digits(x.strip_prefix(['-', '+']).unwrap_or(x))
            }
            Tag::Float => mantissa(&signed(s), false),
        }
    }

    fn resolve(self, s: &str, value: U16) -> Scalar {
        let mut format = None;
        let mut min_fraction_digits = None;
        let value = match self {
            Tag::Str => Value::Str(value),
            Tag::Null => Value::Null,
            Tag::Bool => Value::Bool(s.starts_with(['t', 'T'])),
            Tag::IntOct => {
                format = Some(Format::Oct);
                Value::Num(parse_radix(&s[2..], 8))
            }
            Tag::Int => Value::Num(parse_int10(s)),
            Tag::IntHex => {
                format = Some(Format::Hex);
                Value::Num(parse_radix(&s[2..], 16))
            }
            Tag::FloatNaN => Value::Num(
                if s.ends_with("nan") || s.ends_with("NaN") || s.ends_with("NAN") {
                    f64::NAN
                } else if s.starts_with('-') {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                },
            ),
            Tag::FloatExp => {
                format = Some(Format::Exp);
                Value::Num(parse_float(s))
            }
            Tag::Float => {
                if let Some(dot) = s.find('.')
                    && s.ends_with('0')
                {
                    min_fraction_digits = Some(s.len() - dot - 1);
                }
                Value::Num(parse_float(s))
            }
        };
        Scalar {
            value,
            source: None,
            ty: None,
            format,
            min_fraction_digits,
        }
    }
}

pub(crate) const TIMESTAMP: &str = "tag:yaml.org,2002:timestamp";
pub(crate) const BINARY: &str = "tag:yaml.org,2002:binary";

/// timestamp.js `resolve(str)`: the Date's time value, `None` where the test fails.
pub(crate) fn timestamp(s: &str) -> Option<f64> {
    if !is_timestamp(s) {
        return None;
    }
    let num = |t: &str| t.parse::<f64>().unwrap_or(0.0);
    let (date, rest) = s.split_at(
        s.find(|c: char| !(c.is_ascii_digit() || c == '-'))
            .unwrap_or(s.len()),
    );
    let mut d = date.split('-').map(num);
    let (year, month, day) = (d.next()?, d.next()?, d.next()?);
    let rest = rest.trim_start_matches(['t', 'T', ' ', '\t']);
    let time_end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == ':' || c == '.'))
        .unwrap_or(rest.len());
    let (time, tz) = rest.split_at(time_end);
    let tz = tz.trim_start_matches([' ', '\t']);
    let (hms, frac) = time.split_once('.').unwrap_or((time, ""));
    let mut t = hms.split(':').map(num);
    let (hour, minute, second) = (
        t.next().unwrap_or(0.0),
        t.next().unwrap_or(0.0),
        t.next().unwrap_or(0.0),
    );
    // `(match[7] + '00').substr(1, 3)`
    let millisec = if frac.is_empty() {
        0.0
    } else {
        num(&format!("{frac}00")[..3])
    };
    // Date.UTC: a year 0..=99 is 1900 onward; MakeDay carries the month over.
    let year = if (0.0..=99.0).contains(&year) {
        1900.0 + year
    } else {
        year
    };
    let m = month - 1.0;
    let (y, mn) = (year + (m / 12.0).floor(), m.rem_euclid(12.0));
    let days = days_from_civil(y as i64, mn as i64 + 1) as f64 + day - 1.0;
    let mut ms =
        days * 86_400_000.0 + hour * 3_600_000.0 + minute * 60_000.0 + second * 1000.0 + millisec;
    if !tz.is_empty() && tz != "Z" {
        // parseSexagesimal(tz), hours where it is under 30.
        let (neg, body) = (tz.starts_with('-'), &tz[1..]);
        let mut n = body.split(':').fold(0.0, |n, p| n * 60.0 + num(p));
        if neg {
            n = -n;
        }
        if n.abs() < 30.0 {
            n *= 60.0;
        }
        ms -= 60_000.0 * n;
    }
    Some(ms)
}

/// Days from 1970-01-01 to the first of `month` (1-12) of `year`, proleptic Gregorian.
fn days_from_civil(year: i64, month: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `Buffer.from(src, 'base64')`: the base64 and base64url letters read, anything else skipped,
/// the first `=` ending it. `None` for text past ASCII, which this port does not decode.
pub(crate) fn base64(src: &[u16]) -> Option<Vec<u8>> {
    let mut bits: Vec<u8> = Vec::new();
    for &c in src {
        let v = match u8::try_from(c).ok().filter(u8::is_ascii)? {
            b'=' => break,
            c @ b'A'..=b'Z' => c - b'A',
            c @ b'a'..=b'z' => c - b'a' + 26,
            c @ b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        };
        bits.push(v);
    }
    let mut out = Vec::new();
    for g in bits.chunks(4) {
        let n = g
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &v)| n | (u32::from(v) << (18 - 6 * i)));
        let bytes = n.to_be_bytes();
        out.extend_from_slice(&bytes[1..g.len()]);
    }
    Some(out)
}

/// The yaml-1.1 timestamp test: `yyyy-m-d`, then optionally a time and a zone.
pub(crate) fn is_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    let digits = |i: &mut usize, min: usize, max: usize| -> bool {
        let start = *i;
        while *i < b.len() && *i - start < max && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - start >= min
    };
    let lit = |i: &mut usize, ch: u8| -> bool {
        let ok = *i < b.len() && b[*i] == ch;
        if ok {
            *i += 1;
        }
        ok
    };
    if !(digits(&mut i, 4, 4)
        && lit(&mut i, b'-')
        && digits(&mut i, 1, 2)
        && lit(&mut i, b'-')
        && digits(&mut i, 1, 2))
    {
        return false;
    }
    if i == b.len() {
        return true;
    }
    if b[i] == b't' || b[i] == b'T' {
        i += 1;
    } else {
        let start = i;
        while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
            i += 1;
        }
        if i == start {
            return false;
        }
    }
    if !(digits(&mut i, 1, 2)
        && lit(&mut i, b':')
        && digits(&mut i, 1, 2)
        && lit(&mut i, b':')
        && digits(&mut i, 1, 2))
    {
        return false;
    }
    if lit(&mut i, b'.') && !digits(&mut i, 1, usize::MAX) {
        return false;
    }
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
        i += 1;
    }
    if i == b.len() {
        return true;
    }
    if b[i] == b'Z' {
        return i + 1 == b.len();
    }
    if b[i] != b'-' && b[i] != b'+' {
        return false;
    }
    i += 1;
    // [012]?[0-9]
    let n = b[i..].iter().take_while(|x| x.is_ascii_digit()).count();
    let take = if n >= 2 && matches!(b[i], b'0'..=b'2') && (i + 2 == b.len() || b[i + 2] == b':') {
        2
    } else {
        1
    };
    if n < take {
        return false;
    }
    i += take;
    if i < b.len() && !(lit(&mut i, b':') && digits(&mut i, 2, 2)) {
        return false;
    }
    i == b.len()
}

/// `\.[0-9]+|[0-9]+(\.[0-9]*)?` (exp) or `\.[0-9]+|[0-9]+\.[0-9]*` (float).
fn mantissa(m: &str, dot_optional: bool) -> bool {
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    match m.split_once('.') {
        Some((int, frac)) => {
            (int.is_empty() && !frac.is_empty() && digits(frac))
                || (!int.is_empty() && digits(int) && digits(frac))
        }
        None => dot_optional && !m.is_empty() && digits(m),
    }
}

/// `parseInt(s, 10)` of text `^[-+]?[0-9]+$`.
fn parse_int10(s: &str) -> f64 {
    let neg = s.starts_with('-');
    let n: f64 = s.trim_start_matches(['-', '+']).parse().unwrap_or(f64::NAN);
    if neg { -n } else { n }
}

/// `parseInt(s, radix)` of hex or octal digits.
fn parse_radix(s: &str, radix: u32) -> f64 {
    // shortcut: past 128 bits the digits are summed in f64, which can round apart from V8; such a number in a config is not plausible.
    match u128::from_str_radix(s, radix) {
        Ok(n) => n as f64,
        Err(_) => s.chars().fold(0.0, |acc, ch| {
            acc * f64::from(radix) + f64::from(ch.to_digit(radix).unwrap_or(0))
        }),
    }
}

/// `parseFloat(s)` of text the float tests matched.
fn parse_float(s: &str) -> f64 {
    let t = s.strip_prefix('+').unwrap_or(s);
    let fixed;
    let t = if let Some(rest) = t.strip_prefix("-.") {
        fixed = format!("-0.{rest}");
        fixed.as_str()
    } else if let Some(rest) = t.strip_prefix('.') {
        fixed = format!("0.{rest}");
        fixed.as_str()
    } else {
        t
    };
    t.parse().unwrap_or(f64::NAN)
}

pub struct Resolved {
    pub value: U16,
    pub ty: Option<ScalarType>,
    pub comment: String,
    pub range: [usize; 3],
}

impl Composer<'_> {
    /// `composeScalar(ctx, token, tagToken)`.
    pub fn compose_scalar(&mut self, token: &Token, tag_token: Option<&St>) -> Node {
        let r = match token {
            Token::BlockScalar { .. } => self.resolve_block_scalar(token),
            _ => self.resolve_flow_scalar(token),
        };
        let tag_name = tag_token.and_then(|t| self.tag_name(t));
        let text = String::from_utf16_lossy(&r.value);
        let yaml11 = self.doc_directives.explicit && self.doc_directives.version == "1.1";
        let plain = matches!(token, Token::FlowScalar { ty: Ty::Scalar, .. });
        // timestamp.js and binary.js, known in either schema: a Date, a Buffer.
        let special = match tag_name.as_deref() {
            Some(TIMESTAMP) => timestamp(&text).map(Value::Date).map(Some),
            Some(BINARY) => Some(base64(&r.value).map(Value::Bytes)),
            _ => None,
        };
        if let Some(value) = special {
            let Some(value) = value else {
                self.unsupported("a !!binary scalar past ASCII".into());
                return Node::scalar(Value::Null);
            };
            let mut node = Node::new(crate::nodes::Kind::Scalar(Scalar {
                value,
                source: Some(r.value),
                ty: r.ty,
                format: None,
                min_fraction_digits: None,
            }));
            node.range = Some(r.range);
            node.tag = tag_name;
            if !r.comment.is_empty() {
                node.comment = Some(r.comment);
            }
            return node;
        }
        let tag = if yaml11 {
            // The yaml-1.1 schema: a plain scalar by its tests; a tag other than str is not ported.
            match tag_name.as_deref() {
                // A !!timestamp that is no date fails as in the core schema.
                Some(TIMESTAMP) => {
                    self.find_scalar_tag_by_name(&text, TIMESTAMP, tag_token.unwrap()); // INFALLIBLE: tag_name comes from tag_token
                }
                Some(name) if name != "!" && name != STR => {
                    self.unsupported(format!("the {name} tag in a YAML 1.1 document"));
                }
                Some(_) => {}
                None if plain => match crate::yaml11::resolve(&text) {
                    Ok(Some(value)) => {
                        let mut node = Node::new(crate::nodes::Kind::Scalar(Scalar {
                            value,
                            source: Some(r.value),
                            ty: r.ty,
                            format: None,
                            min_fraction_digits: None,
                        }));
                        node.range = Some(r.range);
                        if !r.comment.is_empty() {
                            node.comment = Some(r.comment);
                        }
                        return node;
                    }
                    Ok(None) => {}
                    Err(what) => self.unsupported(format!("{what} in a YAML 1.1 document")),
                },
                None => {}
            }
            Tag::Str
        } else if let Some(name) = &tag_name {
            self.find_scalar_tag_by_name(&text, name, tag_token.unwrap()) // INFALLIBLE: tag_name comes from tag_token
        } else if plain {
            DEFAULT_TESTED
                .into_iter()
                .find(|t| t.test(&text))
                .unwrap_or(Tag::Str)
        } else {
            Tag::Str
        };
        let mut scalar = tag.resolve(&text, r.value.clone());
        scalar.source = Some(r.value);
        scalar.ty = r.ty;
        let mut node = Node::new(crate::nodes::Kind::Scalar(scalar));
        node.range = Some(r.range);
        node.tag = tag_name;
        if !r.comment.is_empty() {
            node.comment = Some(r.comment);
        }
        node
    }

    fn find_scalar_tag_by_name(&mut self, value: &str, name: &str, tag_token: &St) -> Tag {
        if name == "!" || name == STR {
            return Tag::Str;
        }
        if let Some(t) = DEFAULT_TESTED
            .into_iter()
            .find(|t| t.name() == name && t.test(value))
        {
            return t;
        }
        if KNOWN.contains(&name) && !KNOWN_COLLECTION.contains(&name) {
            // The known tag resolves: a !!timestamp that is no date fails, as yaml's resolve throws.
            if name == TIMESTAMP && !is_timestamp(value) {
                let pos = self.pos_st(tag_token);
                self.on_error(
                    pos,
                    "TAG_RESOLVE_FAILED",
                    "!!timestamp expects a date, starting with yyyy-mm-dd".into(),
                    false,
                );
            } else {
                self.unsupported(format!("the {name} tag"));
            }
            return Tag::Str;
        }
        let pos = self.pos_st(tag_token);
        self.on_error(
            pos,
            "TAG_RESOLVE_FAILED",
            format!("Unresolved tag: {name}"),
            name != STR,
        );
        Tag::Str
    }

    /// `resolveFlowScalar(scalar, strict)`.
    fn resolve_flow_scalar(&mut self, token: &Token) -> Resolved {
        let Token::FlowScalar {
            ty,
            offset,
            src,
            end,
            ..
        } = token
        else {
            let (offset, len) = (token.offset(), token.src().map_or(0, |(s, e)| e - s));
            self.on_error(
                self.pos_token(token),
                "UNEXPECTED_TOKEN",
                format!(
                    "Expected a flow scalar value, but found: {}",
                    token.type_name()
                ),
                false,
            );
            return Resolved {
                value: Vec::new(),
                ty: None,
                comment: String::new(),
                range: [offset, offset + len, offset + len],
            };
        };
        let source = self.b[src.0..src.1].to_vec();
        let offset = *offset;
        let (value, ty) = match ty {
            Ty::SingleQuotedScalar => (
                self.single_quoted_value(&source, offset),
                ScalarType::QuoteSingle,
            ),
            Ty::DoubleQuotedScalar => (
                self.double_quoted_value(&source, offset),
                ScalarType::QuoteDouble,
            ),
            _ => (self.plain_value(&source, offset), ScalarType::Plain),
        };
        let value_end = offset + source.len();
        let (comment, end_offset) = self.resolve_end(end.as_deref(), value_end, true);
        Resolved {
            value,
            ty: Some(ty),
            comment,
            range: [offset, value_end, end_offset],
        }
    }

    fn plain_value(&mut self, source: &[u16], offset: usize) -> U16 {
        let bad = match source
            .first()
            .map(|&x| char::from_u32(u32::from(x)).unwrap_or('\0'))
        {
            Some('\t') => "a tab character".to_string(),
            Some(',') => "flow indicator character ,".to_string(),
            Some('%') => "directive indicator character %".to_string(),
            Some(ch @ ('|' | '>')) => format!("block scalar indicator {ch}"),
            Some(ch @ ('@' | '\u{60}')) => format!("reserved character {ch}"),
            _ => String::new(),
        };
        if !bad.is_empty() {
            self.on_error(
                [offset, offset + 1],
                "BAD_SCALAR_START",
                format!("Plain value cannot start with {bad}"),
                false,
            );
        }
        unfold_lines(source)
    }

    fn single_quoted_value(&mut self, source: &[u16], offset: usize) -> U16 {
        if source.last() != Some(&c('\'')) || source.len() == 1 {
            let at = offset + source.len();
            self.on_error(
                [at, at + 1],
                "MISSING_CHAR",
                "Missing closing 'quote".into(),
                false,
            );
        }
        let inner = if source.len() >= 2 {
            &source[1..source.len() - 1]
        } else {
            &[][..]
        };
        let unfolded = unfold_lines(inner);
        let mut out = Vec::with_capacity(unfolded.len());
        let mut i = 0;
        while i < unfolded.len() {
            out.push(unfolded[i]);
            if unfolded[i] == c('\'') && unfolded.get(i + 1) == Some(&c('\'')) {
                i += 1;
            }
            i += 1;
        }
        out
    }

    fn double_quoted_value(&mut self, source: &[u16], offset: usize) -> U16 {
        let at = |i: usize| source.get(i).copied();
        let mut res: U16 = Vec::new();
        let mut i = 1;
        while i + 1 < source.len() {
            let ch = source[i];
            if ch == c('\r') && at(i + 1) == Some(c('\n')) {
                i += 1;
                continue;
            }
            if ch == c('\n') {
                let (fold, off) = fold_newline(source, i);
                res.extend(fold);
                i = off;
            } else if ch == c('\\') {
                i += 1;
                let next = at(i);
                if let Some(cc) = next.and_then(escape_code) {
                    res.push(cc);
                } else if next == Some(c('\n')) {
                    // skip escaped newlines, but still trim the following line
                    while matches!(at(i + 1), Some(x) if x == c(' ') || x == c('\t')) {
                        i += 1;
                    }
                } else if next == Some(c('\r')) && at(i + 1) == Some(c('\n')) {
                    // skip escaped CRLF newlines, but still trim the following line
                    i += 1;
                    while matches!(at(i + 1), Some(x) if x == c(' ') || x == c('\t')) {
                        i += 1;
                    }
                } else if next == Some(c('x')) || next == Some(c('u')) || next == Some(c('U')) {
                    let length = if next == Some(c('x')) {
                        2
                    } else if next == Some(c('u')) {
                        4
                    } else {
                        8
                    };
                    res.extend(self.parse_char_code(source, i + 1, length, offset));
                    i += length;
                } else {
                    let raw: U16 = source[i - 1..(i + 1).min(source.len())].to_vec();
                    self.bad_escape([offset + i - 1, offset + i], &raw);
                    res.extend(raw);
                }
            } else if ch == c(' ') || ch == c('\t') {
                // trim trailing whitespace
                let ws_start = i;
                while matches!(at(i + 1), Some(x) if x == c(' ') || x == c('\t')) {
                    i += 1;
                }
                let next = at(i + 1);
                if next != Some(c('\n')) && !(next == Some(c('\r')) && at(i + 2) == Some(c('\n'))) {
                    res.extend_from_slice(&source[ws_start..=i]);
                }
            } else {
                res.push(ch);
            }
            i += 1;
        }
        if source.last() != Some(&c('"')) || source.len() == 1 {
            let at = offset + source.len();
            self.on_error(
                [at, at + 1],
                "MISSING_CHAR",
                "Missing closing \"quote".into(),
                false,
            );
        }
        res
    }

    /// `Invalid escape sequence ${raw}`, its units kept where `raw` cuts a surrogate pair.
    fn bad_escape(&mut self, pos: [usize; 2], raw: &[u16]) {
        let units: U16 = "Invalid escape sequence "
            .encode_utf16()
            .chain(raw.iter().copied())
            .collect();
        self.on_error(
            pos,
            "BAD_DQ_ESCAPE",
            String::from_utf16_lossy(&units),
            false,
        );
        if let (Err(_), Some(e)) = (String::from_utf16(&units), self.errors.last_mut()) {
            e.units = Some(units);
        }
    }

    fn parse_char_code(&mut self, source: &[u16], at: usize, length: usize, offset: usize) -> U16 {
        let cc = &source[at.min(source.len())..(at + length).min(source.len())];
        let ok = cc.len() == length && cc.iter().all(|&x| x < 128 && (x as u8).is_ascii_hexdigit());
        let code = if ok {
            u32::from_str_radix(&String::from_utf16_lossy(cc), 16).ok()
        } else {
            None
        };
        match code.filter(|&n| n <= 0x10ffff) {
            Some(n) if n >= 0x10000 => {
                let n = n - 0x10000;
                vec![0xd800 + (n >> 10) as u16, 0xdc00 + (n & 0x3ff) as u16]
            }
            Some(n) => vec![n as u16],
            None => {
                let raw = source[at - 2..(at + length).min(source.len())].to_vec();
                self.bad_escape([offset + at - 2, offset + at - 1], &raw);
                raw
            }
        }
    }

    /// `resolveBlockScalar(ctx, scalar)`.
    fn resolve_block_scalar(&mut self, token: &Token) -> Resolved {
        let Token::BlockScalar {
            offset,
            indent: scalar_indent,
            props,
            src,
        } = token
        else {
            unreachable!() // INFALLIBLE: the caller passes a block scalar token
        };
        let start = *offset;
        let Some(header) = self.parse_block_scalar_header(start, props) else {
            return Resolved {
                value: Vec::new(),
                ty: None,
                comment: String::new(),
                range: [start, start, start],
            };
        };
        let b = self.b;
        let source = &b[src.0..src.1];
        let ty = if header.mode == c('>') {
            ScalarType::BlockFolded
        } else {
            ScalarType::BlockLiteral
        };
        let lines = if source.is_empty() {
            Vec::new()
        } else {
            split_lines(source)
        };
        let is_blank = |content: &[u16]| content.is_empty() || content == [c('\r')];
        // determine the end of content & start of chomping
        let mut chomp_start = lines.len();
        for i in (0..lines.len()).rev() {
            if is_blank(lines[i].1) {
                chomp_start = i;
            } else {
                break;
            }
        }
        // shortcut for empty contents
        if chomp_start == 0 {
            let value = if header.chomp == Some(c('+')) && !lines.is_empty() {
                vec![c('\n'); 1.max(lines.len() - 1)]
            } else {
                Vec::new()
            };
            let end = start + header.length + source.len();
            return Resolved {
                value,
                ty: Some(ty),
                comment: header.comment,
                range: [start, end, end],
            };
        }
        // find the indentation level to trim from start
        let mut trim_indent = (*scalar_indent + header.indent as i64).max(0) as usize;
        let mut offset = start + header.length;
        let mut content_start = 0;
        for (i, (indent, content)) in lines.iter().enumerate().take(chomp_start) {
            if is_blank(content) {
                if header.indent == 0 && indent.len() > trim_indent {
                    trim_indent = indent.len();
                }
            } else {
                if indent.len() < trim_indent {
                    let at = offset + indent.len();
                    self.on_error([at, at + 1], "MISSING_CHAR", "Block scalars with more-indented leading empty lines must use an explicit indentation indicator".into(), false);
                }
                if header.indent == 0 {
                    trim_indent = indent.len();
                }
                content_start = i;
                if trim_indent == 0 && !self.at_root {
                    self.on_error(
                        [offset, offset + 1],
                        "BAD_INDENT",
                        "Block scalar values in collections must be indented".into(),
                        false,
                    );
                }
                break;
            }
            offset += indent.len() + content.len() + 1;
        }
        // include trailing more-indented empty lines in content
        for i in (chomp_start..lines.len()).rev() {
            if lines[i].0.len() > trim_indent {
                chomp_start = i + 1;
            }
        }
        let slice_from = |s: &[u16], k: usize| -> U16 { s[k.min(s.len())..].to_vec() };
        let mut value: U16 = Vec::new();
        let mut sep: U16 = Vec::new();
        let mut prev_more_indented = false;
        // leading whitespace is kept intact
        for line in lines.iter().take(content_start) {
            value.extend(slice_from(line.0, trim_indent));
            value.push(c('\n'));
        }
        for line in lines.iter().take(chomp_start).skip(content_start) {
            let (mut indent, mut content) = (line.0, line.1);
            offset += indent.len() + content.len() + 1;
            let crlf = content.last() == Some(&c('\r'));
            if crlf {
                content = &content[..content.len() - 1];
            }
            if !content.is_empty() && indent.len() < trim_indent {
                let what = if header.indent != 0 {
                    "explicit indentation indicator"
                } else {
                    "first line"
                };
                let at = offset - content.len() - if crlf { 2 } else { 1 };
                self.on_error(
                    [at, at + 1],
                    "BAD_INDENT",
                    format!("Block scalar lines must not be less indented than their {what}"),
                    false,
                );
                indent = &[];
            }
            if ty == ScalarType::BlockLiteral {
                value.extend(&sep);
                value.extend(slice_from(indent, trim_indent));
                value.extend(content);
                sep = vec![c('\n')];
            } else if indent.len() > trim_indent || content.first() == Some(&c('\t')) {
                // more-indented content within a folded block
                if sep == [c(' ')] {
                    sep = vec![c('\n')];
                } else if !prev_more_indented && sep == [c('\n')] {
                    sep = vec![c('\n'), c('\n')];
                }
                value.extend(&sep);
                value.extend(slice_from(indent, trim_indent));
                value.extend(content);
                sep = vec![c('\n')];
                prev_more_indented = true;
            } else if content.is_empty() {
                // empty line
                if sep == [c('\n')] {
                    value.push(c('\n'));
                } else {
                    sep = vec![c('\n')];
                }
            } else {
                value.extend(&sep);
                value.extend(content);
                sep = vec![c(' ')];
                prev_more_indented = false;
            }
        }
        match header.chomp {
            Some(x) if x == c('-') => {}
            Some(x) if x == c('+') => {
                for line in &lines[chomp_start..] {
                    value.push(c('\n'));
                    value.extend(slice_from(line.0, trim_indent));
                }
                if value.last() != Some(&c('\n')) {
                    value.push(c('\n'));
                }
            }
            _ => value.push(c('\n')),
        }
        let end = start + header.length + source.len();
        Resolved {
            value,
            ty: Some(ty),
            comment: header.comment,
            range: [start, end, end],
        }
    }

    fn parse_block_scalar_header(&mut self, offset: usize, props: &[Token]) -> Option<Header> {
        let Some(Token::Src(St {
            ty: Ty::BlockScalarHeader,
            src,
            ..
        })) = props.first()
        else {
            let pos = props
                .first()
                .map_or([offset, offset + 1], |t| self.pos_token(t));
            self.on_error(
                pos,
                "IMPOSSIBLE",
                "Block scalar header not found".into(),
                false,
            );
            return None;
        };
        let b = self.b;
        let source = &b[src.0..src.1];
        let mode = source[0];
        let mut indent = 0;
        let mut chomp = None;
        let mut error = None;
        for (i, &ch) in source.iter().enumerate().skip(1) {
            if chomp.is_none() && (ch == c('-') || ch == c('+')) {
                chomp = Some(ch);
            } else {
                let n = if (c('0')..=c('9')).contains(&ch) {
                    usize::from(ch - c('0'))
                } else {
                    0
                };
                if indent == 0 && n != 0 {
                    indent = n;
                } else if error.is_none() {
                    error = Some(offset + i);
                }
            }
        }
        if let Some(at) = error {
            let text = String::from_utf16_lossy(source);
            self.on_error(
                [at, at + 1],
                "UNEXPECTED_TOKEN",
                format!("Block scalar header includes extra characters: {text}"),
                false,
            );
        }
        let mut has_space = false;
        let mut comment = String::new();
        let mut length = source.len();
        for token in &props[1..] {
            match token {
                Token::Src(st) if st.ty == Ty::Space || st.ty == Ty::Newline => {
                    has_space |= st.ty == Ty::Space;
                    length += st.len();
                }
                Token::Src(st) if st.ty == Ty::Comment => {
                    if !has_space {
                        let pos = self.pos_st(st);
                        self.on_error(pos, "MISSING_CHAR", "Comments must be separated from other tokens by white space characters".into(), false);
                    }
                    length += st.len();
                    comment = String::from_utf16_lossy(&self.b[st.src.0 + 1..st.src.1]);
                }
                Token::Error { message, src, .. } => {
                    let pos = self.pos_token(token);
                    self.on_error(pos, "UNEXPECTED_TOKEN", message.clone(), false);
                    length += src.1 - src.0;
                }
                other => {
                    let pos = self.pos_token(other);
                    self.on_error(
                        pos,
                        "UNEXPECTED_TOKEN",
                        format!(
                            "Unexpected token in block scalar header: {}",
                            other.type_name()
                        ),
                        false,
                    );
                    if let Some((s, e)) = other.src() {
                        length += e - s;
                    }
                }
            }
        }
        Some(Header {
            mode,
            indent,
            chomp,
            comment,
            length,
        })
    }
}

struct Header {
    mode: u16,
    indent: usize,
    chomp: Option<u16>,
    comment: String,
    length: usize,
}

/// `splitLines(source)`: each line as `[indent, content]`.
fn split_lines(source: &[u16]) -> Vec<(&[u16], &[u16])> {
    source
        .split(|&x| x == c('\n'))
        .map(|line| {
            let k = line.iter().take_while(|&&x| x == c(' ')).count();
            (&line[..k], &line[k..])
        })
        .collect()
}

fn escape_code(ch: u16) -> Option<u16> {
    Some(match char::from_u32(u32::from(ch))? {
        '0' => 0,
        'a' => 7,
        'b' => 8,
        'e' => 0x1b,
        'f' => 0x0c,
        'n' => c('\n'),
        'r' => c('\r'),
        't' => c('\t'),
        'v' => 0x0b,
        'N' => 0x85,
        '_' => 0xa0,
        'L' => 0x2028,
        'P' => 0x2029,
        ' ' => c(' '),
        '"' => c('"'),
        '/' => c('/'),
        '\\' => c('\\'),
        '\t' => c('\t'),
        _ => return None,
    })
}

/// `foldNewline(source, offset)`: one newline folds to a space, more to one fewer newlines.
fn fold_newline(source: &[u16], mut offset: usize) -> (U16, usize) {
    let mut fold = Vec::new();
    let mut ch = source.get(offset + 1).copied();
    while matches!(ch, Some(x) if x == c(' ') || x == c('\t') || x == c('\n') || x == c('\r')) {
        if ch == Some(c('\r')) && source.get(offset + 2) != Some(&c('\n')) {
            break;
        }
        if ch == Some(c('\n')) {
            fold.push(c('\n'));
        }
        offset += 1;
        ch = source.get(offset + 1).copied();
    }
    if fold.is_empty() {
        fold.push(c(' '));
    }
    (fold, offset)
}

fn is_ws(x: u16) -> bool {
    x == c(' ') || x == c('\t')
}

/// `unfoldLines(source)`: line folding of plain and single-quoted scalars.
fn unfold_lines(source: &[u16]) -> U16 {
    let Some(first_nl) = source.iter().position(|&x| x == c('\n')) else {
        return source.to_vec();
    };
    let strip_cr = |line: &[u16]| -> U16 {
        match line.last() {
            Some(&x) if x == c('\r') => line[..line.len() - 1].to_vec(),
            _ => line.to_vec(),
        }
    };
    let trim_end = |mut s: U16| -> U16 {
        while s.last().is_some_and(|&x| is_ws(x)) {
            s.pop();
        }
        s
    };
    let mut res = trim_end(strip_cr(&source[..first_nl]));
    let mut sep: U16 = vec![c(' ')];
    let mut pos = first_nl + 1;
    while let Some(k) = source[pos..].iter().position(|&x| x == c('\n')) {
        let line = strip_cr(&source[pos..pos + k]);
        let start = line.iter().take_while(|&&x| is_ws(x)).count();
        let lm = trim_end(line[start..].to_vec());
        if lm.is_empty() {
            if sep == [c('\n')] {
                res.extend(&sep);
            } else {
                sep = vec![c('\n')];
            }
        } else {
            res.extend(&sep);
            res.extend(lm);
            sep = vec![c(' ')];
        }
        pos += k + 1;
    }
    let rest = &source[pos..];
    let start = rest.iter().take_while(|&&x| is_ws(x)).count();
    res.extend(sep);
    res.extend(&rest[start..]);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s16(s: &str) -> U16 {
        s.encode_utf16().collect()
    }

    #[test]
    fn number_tests_follow_the_core_schema() {
        assert!(Tag::Int.test("+12") && !Tag::Int.test("1.5"));
        assert!(Tag::Float.test(".5") && Tag::Float.test("1.") && !Tag::Float.test("1"));
        assert!(
            Tag::FloatExp.test("1e3") && Tag::FloatExp.test(".5E-2") && !Tag::FloatExp.test("e3")
        );
        assert_eq!(parse_float("-.5"), -0.5);
        assert!(
            is_timestamp("2026-1-2")
                && is_timestamp("2026-01-02T03:04:05.5 +05:30")
                && is_timestamp("2026-01-02 3:04:05Z")
        );
        assert!(
            !is_timestamp("2026-01-02T")
                && !is_timestamp("1.50")
                && !is_timestamp("2026-01-02T03:04:05+5:3")
        );
        assert_eq!(unfold_lines(&s16("a \n  b\n\n c")), s16("a b\nc"));
    }
}
