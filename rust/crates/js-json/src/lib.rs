//! `JSON.parse` as V8 runs it, for the ports that read JSON lines, and the way back to JS through
//! the bridge's markers: lone surrogates, numbers past f64, -0 and repeated keys stay as in JS.

#![forbid(unsafe_code)]

pub mod bridge;

use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// A value `JSON.parse` returns. Strings are UTF-16, as in JS, so lone surrogates survive.
#[derive(Debug, Clone, PartialEq)]
pub enum Js {
    /// undefined, as a yaml merge reads a !!set source's string item of one character.
    Undefined,
    Null,
    Bool(bool),
    Num(f64),
    Str(Vec<u16>),
    Arr(Vec<Js>),
    /// Keys in insertion order; a repeated key keeps its first place and takes its last value.
    Obj(Vec<(Vec<u16>, Js)>),
    /// A Date by its time value (NaN for an invalid one).
    Date(f64),
    /// A Node Buffer's bytes.
    Buffer(Vec<u8>),
    /// A Map's entries in insertion order.
    Map(Vec<(Js, Js)>),
    /// A Set's items in insertion order.
    Set(Vec<Js>),
}

// shortcut: V8 parses any depth, but past MAX_DEPTH a line reads as not JSON here; move to an explicit stack if a real payload nests that deep.
const MAX_DEPTH: usize = 2000;

/// The bridge's marker keys: an object holding one of these alone crosses wrapped under `$object`.
pub const MARKER_KEYS: [&str; 10] = [
    "$undefined",
    "$utf16",
    "$num",
    "$bigint",
    "$date",
    "$bytes",
    "$buffer",
    "$map",
    "$set",
    "$object",
];

impl Js {
    /// `v[key]` on an object; `None` for a missing key or a value that is not an object.
    pub fn get(&self, key: &str) -> Option<&Js> {
        match self {
            Js::Obj(entries) => entries
                .iter()
                .find(|(k, _)| k.iter().copied().eq(key.encode_utf16()))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    /// The value as the bridge sends it back to JS.
    pub fn to_value(&self) -> Value {
        match self {
            Js::Undefined => json!({ "$undefined": true }),
            Js::Null => Value::Null,
            Js::Bool(b) => Value::Bool(*b),
            Js::Num(n) => number(*n),
            Js::Str(s) => string(s),
            Js::Arr(items) => Value::Array(items.iter().map(Js::to_value).collect()),
            Js::Obj(entries) => {
                let map: Map<String, Value> = entries
                    .iter()
                    .map(|(k, v)| (String::from_utf16_lossy(k), v.to_value()))
                    .collect();
                let marker_shaped =
                    map.len() == 1 && map.keys().all(|k| MARKER_KEYS.contains(&k.as_str()));
                if marker_shaped {
                    json!({ "$object": map })
                } else {
                    Value::Object(map)
                }
            }
            Js::Date(t) => json!({ "$date": iso_date(*t) }),
            Js::Buffer(b) => json!({ "$buffer": b }),
            Js::Map(entries) => json!({
                "$map": entries.iter().map(|(k, v)| json!([k.to_value(), v.to_value()])).collect::<Vec<_>>()
            }),
            Js::Set(items) => json!({ "$set": items.iter().map(Js::to_value).collect::<Vec<_>>() }),
        }
    }
}

/// `date.toISOString()` of a time value, or the bridge's `Invalid` for NaN or past TimeClip.
pub fn iso_date(t: f64) -> String {
    if !t.is_finite() || t.abs() > 8.64e15 {
        return "Invalid".into();
    }
    let ms = t as i64;
    let days = ms.div_euclid(86_400_000);
    let in_day = ms.rem_euclid(86_400_000);
    // civil_from_days (Howard Hinnant), proleptic Gregorian as ECMAScript's.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let year = if (0..=9999).contains(&y) {
        format!("{y:04}")
    } else {
        format!("{}{:06}", if y < 0 { '-' } else { '+' }, y.abs())
    };
    format!(
        "{year}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        in_day / 3_600_000,
        in_day / 60_000 % 60,
        in_day / 1000 % 60,
        in_day % 1000
    )
}

/// `isObj(v) ? v : undefined`: a plain object, not an array or null.
pub fn obj(v: Option<&Js>) -> Option<&Js> {
    v.filter(|v| matches!(v, Js::Obj(_)))
}

/// `typeof v === 'string' ? v : undefined`, as UTF-16.
pub fn text(v: Option<&Js>) -> Option<&[u16]> {
    match v {
        Some(Js::Str(s)) => Some(s),
        _ => None,
    }
}

/// `v === s` for a string `s`.
pub fn is(v: Option<&Js>, s: &str) -> bool {
    text(v).is_some_and(|u| u.iter().copied().eq(s.encode_utf16()))
}

/// `typeof v === 'number' ? v : undefined`.
pub fn num(v: Option<&Js>) -> Option<f64> {
    match v {
        Some(Js::Num(n)) => Some(*n),
        _ => None,
    }
}

/// `typeof v === 'string' ? v : ''`.
pub fn str_or_empty(v: Option<&Js>) -> Value {
    string(text(v).unwrap_or_default())
}

/// `typeof v === 'string' ? v : undefined`.
pub fn str_or_undefined(v: Option<&Js>) -> Value {
    text(v).map_or_else(undefined, string)
}

/// `typeof v === 'number' ? v : undefined`.
pub fn num_or_undefined(v: Option<&Js>) -> Value {
    num(v).map_or_else(undefined, number)
}

/// `isObj(v) ? v : {}`.
pub fn obj_or_empty(v: Option<&Js>) -> Value {
    obj(v).map_or_else(|| json!({}), Js::to_value)
}

/// `Array.isArray(v) ? v : []`.
pub fn list(v: Option<&Js>) -> &[Js] {
    match v {
        Some(Js::Arr(items)) => items,
        _ => &[],
    }
}

/// JS `undefined` inside a result: `{ a: undefined }` is not `{ a: null }`.
pub fn undefined() -> Value {
    json!({ "$undefined": true })
}

/// A JS string from UTF-16 code units: a plain string when well-formed, else the `$utf16` marker.
pub fn string(units: &[u16]) -> Value {
    match String::from_utf16(units) {
        Ok(s) => Value::String(s),
        Err(_) => json!({ "$utf16": units }),
    }
}

/// A JS number; NaN, the infinities and -0 cross as `$num` markers.
pub fn number(n: f64) -> Value {
    if n.is_nan() {
        json!({ "$num": "NaN" })
    } else if n.is_infinite() {
        json!({ "$num": if n > 0.0 { "Infinity" } else { "-Infinity" } })
    } else if n == 0.0 && n.is_sign_negative() {
        json!({ "$num": "-0" })
    } else if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        Value::from(n as i64)
    } else {
        Value::from(n)
    }
}

/// `JSON.parse(text)`, or `None` where it throws.
pub fn parse(text: &str) -> Option<Js> {
    let mut p = Parser { s: text, i: 0 };
    let v = p.value(0)?;
    p.ws();
    (p.i == text.len()).then_some(v)
}

struct Parser<'a> {
    s: &'a str,
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.as_bytes().get(self.i).copied()
    }

    fn ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        let hit = self.peek() == Some(c);
        if hit {
            self.i += 1;
        }
        hit
    }

    fn word(&mut self, w: &str, v: Js) -> Option<Js> {
        self.s[self.i..].starts_with(w).then(|| {
            self.i += w.len();
            v
        })
    }

    fn digits(&mut self) {
        while self.peek().is_some_and(|b| b.is_ascii_digit()) {
            self.i += 1;
        }
    }

    fn value(&mut self, depth: usize) -> Option<Js> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.ws();
        match self.peek()? {
            b'{' => self.object(depth),
            b'[' => self.array(depth),
            b'"' => self.string().map(Js::Str),
            b't' => self.word("true", Js::Bool(true)),
            b'f' => self.word("false", Js::Bool(false)),
            b'n' => self.word("null", Js::Null),
            _ => self.number(),
        }
    }

    fn object(&mut self, depth: usize) -> Option<Js> {
        self.i += 1;
        let mut entries: Vec<(Vec<u16>, Js)> = Vec::new();
        let mut seen: HashMap<Vec<u16>, usize> = HashMap::new();
        self.ws();
        if self.eat(b'}') {
            return Some(Js::Obj(entries));
        }
        loop {
            self.ws();
            if self.peek() != Some(b'"') {
                return None;
            }
            let key = self.string()?;
            self.ws();
            if !self.eat(b':') {
                return None;
            }
            let v = self.value(depth + 1)?;
            match seen.get(&key) {
                Some(&at) => entries[at].1 = v,
                None => {
                    seen.insert(key.clone(), entries.len());
                    entries.push((key, v));
                }
            }
            self.ws();
            if !self.eat(b',') {
                return self.eat(b'}').then_some(Js::Obj(entries));
            }
        }
    }

    fn array(&mut self, depth: usize) -> Option<Js> {
        self.i += 1;
        let mut items = Vec::new();
        self.ws();
        if self.eat(b']') {
            return Some(Js::Arr(items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.ws();
            if !self.eat(b',') {
                return self.eat(b']').then_some(Js::Arr(items));
            }
        }
    }

    fn number(&mut self) -> Option<Js> {
        let start = self.i;
        self.eat(b'-');
        match self.peek()? {
            b'0' => self.i += 1,
            b'1'..=b'9' => self.digits(),
            _ => return None,
        }
        if self.eat(b'.') {
            if !self.peek()?.is_ascii_digit() {
                return None;
            }
            self.digits();
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.i += 1;
            if !self.eat(b'+') {
                self.eat(b'-');
            }
            if !self.peek()?.is_ascii_digit() {
                return None;
            }
            self.digits();
        }
        // Rust's parse rounds correctly, as V8 does, and overflows to infinity as it does.
        self.s[start..self.i].parse().ok().map(Js::Num)
    }

    fn string(&mut self) -> Option<Vec<u16>> {
        self.i += 1;
        let mut out = Vec::new();
        loop {
            let c = self.s[self.i..].chars().next()?;
            self.i += c.len_utf8();
            match c {
                '"' => return Some(out),
                '\\' => {
                    let e = self.peek()?;
                    self.i += 1;
                    out.push(match e {
                        b'"' => 0x22,
                        b'\\' => 0x5c,
                        b'/' => 0x2f,
                        b'b' => 0x08,
                        b'f' => 0x0c,
                        b'n' => 0x0a,
                        b'r' => 0x0d,
                        b't' => 0x09,
                        b'u' => {
                            let hex = self.s.get(self.i..self.i + 4)?;
                            if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                                return None;
                            }
                            self.i += 4;
                            u16::from_str_radix(hex, 16).ok()?
                        }
                        _ => return None,
                    });
                }
                c if (c as u32) < 0x20 => return None,
                c => out.extend_from_slice(c.encode_utf16(&mut [0; 2])),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_what_v8_parses() {
        let v = parse(r#" {"a":1,"b":[true,null],"a":-0} "#).unwrap();
        assert_eq!(v.get("a"), Some(&Js::Num(-0.0)));
        assert_eq!(
            v.to_value().to_string(),
            r#"{"a":{"$num":"-0"},"b":[true,null]}"#
        );
        assert_eq!(parse("1e400"), Some(Js::Num(f64::INFINITY)));
        let lone = ["\"", "\\", "u", "d800\""].concat();
        assert_eq!(parse(&lone), Some(Js::Str(vec![0xd800])));
    }

    #[test]
    fn refuses_what_v8_refuses() {
        for bad in [
            "",
            "01",
            "1.",
            "-",
            "[1,]",
            "{\"a\":1,}",
            "'a'",
            "\"\t\"",
            "{} {}",
            "tru",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn wraps_marker_shaped_objects() {
        let v = parse(r#"{"$num":"NaN"}"#).unwrap();
        assert_eq!(v.to_value(), json!({ "$object": { "$num": "NaN" } }));
    }
}
