//! JSON as JavaScript reads and writes it: `JSON.parse` where serde_json reads it alike, `JSON.stringify(value, null, gap)` with each number printed as
//! Number.prototype.toString prints it (serde_json would print 1.0 or 1e-7 its own way), whether a
//! value `JSON.parse` read is written back the same (`plain`, for files core rewrites whole:
//! agents/hooks.ts `read` and `write`), and toFixed for the dollar amounts core prints. A value is
//! not plain with a number that is not a safe integer (JS writes `1.0` as `1`), or a key JS orders
//! first (an array index) or treats apart (`__proto__`).

use cli_help::js::number_to_string;
use serde_json::Value;

/// Object.prototype's names, which a lookup in a plain object finds too.
pub const PROTO: [&str; 12] = [
    "constructor",
    "__proto__",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// `JSON.parse(text)`, read by the js-json unit as V8 reads it: `Some(None)` where it throws;
/// `None` for a value a serde_json `Value` cannot hold (a lone surrogate in a string or key, a
/// number past f64's range, which JS reads as Infinity), or nesting past the unit's depth.
pub fn parse(text: &str) -> Option<Option<Value>> {
    match ::js_json::parse(text) {
        Some(js) => value_of(&js).map(Some),
        None => (text.bytes().filter(|c| matches!(c, b'[' | b'{')).count() < 2000).then_some(None),
    }
}

/// A JS value as serde_json holds it, numbers as JS holds them (`number`); `None` for one it
/// cannot hold.
fn value_of(js: &::js_json::Js) -> Option<Value> {
    use ::js_json::Js;
    Some(match js {
        Js::Null => Value::Null,
        Js::Bool(b) => Value::Bool(*b),
        Js::Num(n) if n.is_finite() => number(*n),
        Js::Num(_) => return None,
        Js::Str(units) => Value::String(String::from_utf16(units).ok()?),
        Js::Arr(items) => Value::Array(items.iter().map(value_of).collect::<Option<_>>()?),
        // JSON.parse makes none of these.
        Js::Undefined | Js::Date(_) | Js::Buffer(_) | Js::Map(_) | Js::Set(_) => return None,
        // A bridge-marker-shaped object would print as the marker (`marker`): JSON.parse_js's.
        Js::Obj(entries)
            if entries.len() == 1
                && ::js_json::MARKER_KEYS
                    .iter()
                    .any(|m| entries[0].0.iter().copied().eq(m.encode_utf16())) =>
        {
            return None;
        }
        Js::Obj(entries) => Value::Object(
            entries
                .iter()
                .map(|(k, v)| {
                    let k = String::from_utf16(k)
                        .ok()
                        .filter(|k| !k.contains(KEY_ESC))?;
                    Some((k, value_of(v)?))
                })
                .collect::<Option<_>>()?,
        ),
    })
}

/// `parse`, and where it cannot hold the value, `parse_js`'s when its only markers are strings
/// with a lone surrogate (`text_of` reads them); `None` past that.
pub fn parse_strings(text: &str) -> Option<Option<Value>> {
    fn strings_only(v: &Value) -> bool {
        match (v, marker(v)) {
            (_, Some(Marker::Utf16(_))) => true,
            (_, Some(_)) => false,
            (Value::Array(items), _) => items.iter().all(strings_only),
            (Value::Object(map), _) => map.values().all(strings_only),
            _ => true,
        }
    }
    match parse(text) {
        Some(parsed) => Some(parsed),
        None => parse_js(text).filter(strings_only).map(Some),
    }
}

/// `JSON.parse(text)` for a log or transcript Mesa only reads, where one odd value must not hide
/// the rest: a lone surrogate (half an emoji a tool cut) reads as U+FFFD and a number past f64 as
/// null. `None` for a line that is not JSON. Never for a file that is
/// rewritten (`parse`); a hook's payload is logged as read here, rather than not at all.
pub fn parse_lossy(text: &str) -> Option<Value> {
    ::js_json::parse(text).map(|js| lossy_value(&js))
}

fn lossy_value(js: &::js_json::Js) -> Value {
    use ::js_json::Js;
    match js {
        Js::Bool(b) => Value::Bool(*b),
        Js::Num(n) if n.is_finite() => number(*n),
        Js::Str(units) => Value::String(String::from_utf16_lossy(units)),
        Js::Arr(items) => Value::Array(items.iter().map(lossy_value).collect()),
        Js::Obj(entries) => Value::Object(
            entries
                .iter()
                .map(|(k, v)| (String::from_utf16_lossy(k), lossy_value(v)))
                .collect(),
        ),
        // JSON.parse makes none of the rest.
        _ => Value::Null,
    }
}

/// `JSON.parse(text)` holding every value JS reads: a lone surrogate, a number past f64
/// (Infinity) and a marker-shaped object as the js-json unit's bridge markers (`marker`), a key
/// with a lone surrogate as `key_of` holds it, all of which the writers here and in shared/formats/yaml.rs print
/// as JS does. `None` where it throws.
pub fn parse_js(text: &str) -> Option<Value> {
    ::js_json::parse(text).map(|js| held(&js))
}

fn held(js: &::js_json::Js) -> Value {
    use ::js_json::Js;
    match js {
        Js::Null => Value::Null,
        Js::Bool(b) => Value::Bool(*b),
        Js::Num(n) => ::js_json::number(*n),
        Js::Str(units) => ::js_json::string(units),
        Js::Arr(items) => Value::Array(items.iter().map(held).collect()),
        // JSON.parse makes none of these; the bridge's markers stand for them.
        Js::Undefined | Js::Date(_) | Js::Buffer(_) | Js::Map(_) | Js::Set(_) => js.to_value(),
        Js::Obj(entries) => {
            let map = object_order(entries.iter().map(|(k, v)| (key_of(k), held(v))).collect());
            let shaped = map.len() == 1
                && map
                    .keys()
                    .all(|k| ::js_json::MARKER_KEYS.contains(&k.as_str()));
            if shaped {
                serde_json::json!({ "$object": map })
            } else {
                Value::Object(map)
            }
        }
    }
}

/// What stands for a lone surrogate in an object key (`key_of`): a noncharacter.
const KEY_ESC: char = '\u{10FFFE}';

/// An object key of UTF-16 units as a Rust string: a lone surrogate as `KEY_ESC` and its four hex
/// digits, `KEY_ESC` itself as `KEY_ESC` and `0000` (no surrogate's digits), the rest as it is.
pub fn key_of(units: &[u16]) -> String {
    let mut out = String::new();
    for c in char::decode_utf16(units.iter().copied()) {
        match c {
            Ok(KEY_ESC) => out.push_str(&format!("{KEY_ESC}0000")),
            Ok(c) => out.push(c),
            Err(e) => out.push_str(&format!("{KEY_ESC}{:04x}", e.unpaired_surrogate())),
        }
    }
    out
}

/// The UTF-16 units of a key `key_of` made.
pub fn key_units(key: &str) -> Vec<u16> {
    let mut out = Vec::new();
    let mut rest = key;
    while let Some(at) = rest.find(KEY_ESC) {
        out.extend(rest[..at].encode_utf16());
        let hex = &rest[at + KEY_ESC.len_utf8()..];
        match u16::from_str_radix(hex.get(..4).unwrap_or_default(), 16) {
            Ok(0) => out.extend(KEY_ESC.encode_utf16(&mut [0; 2]).iter()),
            Ok(unit) => out.push(unit),
            Err(_) => out.extend(KEY_ESC.encode_utf16(&mut [0; 2]).iter()),
        }
        rest = hex.get(4..).unwrap_or_default();
    }
    out.extend(rest.encode_utf16());
    out
}

/// The JSON object in what an agent answered, whatever it wrote around it.
pub(crate) fn object_in(answer: &str) -> Option<Value> {
    let (from, to) = (answer.find('{')?, answer.rfind('}')?);
    serde_json::from_str(answer.get(from..=to)?).ok()
}

/// The text `key` of `v` holds; empty for none.
pub fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// A JS string `units` reads, held as `key_of` holds it, so Rust's string search and trim act on it as
/// JS's do (the escape is neither space nor a word character).
pub fn text_of(v: &Value) -> Option<String> {
    units(v).map(|u| key_of(&u))
}

/// A Rust string as `text_of` holds a JS string.
pub fn hold(text: &str) -> String {
    key_of(&text.encode_utf16().collect::<Vec<_>>())
}

/// The JS string `text_of` held, as a value the writers here print as JS does.
pub fn held_text(text: &str) -> Value {
    string(&key_units(text))
}

/// The JS string `text_of` held, as a Rust string; none when it holds a lone surrogate.
pub fn held_plain(text: &str) -> Option<String> {
    String::from_utf16(&key_units(text)).ok()
}

/// The JS string `text_of` held, as Node writes it to a terminal: a lone surrogate as U+FFFD.
pub fn held_lossy(text: &str) -> String {
    String::from_utf16_lossy(&key_units(text))
}

/// A value JSON cannot write as it is, as the js-json unit's `to_value` marks it.
pub enum Marker<'a> {
    /// A string holding a lone surrogate, as UTF-16.
    Utf16(Vec<u16>),
    /// NaN, Infinity, -Infinity or -0.
    Num(f64),
    Undefined,
    /// An object shaped like a marker, as it is.
    Object(&'a serde_json::Map<String, Value>),
}

/// The marker `value` is, if it is one.
pub fn marker(value: &Value) -> Option<Marker<'_>> {
    let map = value.as_object().filter(|m| m.len() == 1)?;
    let (key, v) = map.iter().next()?;
    Some(match (key.as_str(), v) {
        ("$utf16", Value::Array(units)) => Marker::Utf16(
            units
                .iter()
                .map(|u| u.as_u64().and_then(|u| u16::try_from(u).ok()))
                .collect::<Option<_>>()?,
        ),
        ("$num", Value::String(n)) => Marker::Num(match n.as_str() {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            "-0" => -0.0,
            _ => return None,
        }),
        ("$undefined", Value::Bool(true)) => Marker::Undefined,
        ("$object", Value::Object(inner)) => Marker::Object(inner),
        _ => return None,
    })
}

/// `typeof v === 'string'`: its UTF-16 units, a lone surrogate's marker too.
pub fn units(v: &Value) -> Option<Vec<u16>> {
    match (v, marker(v)) {
        (Value::String(s), _) => Some(s.encode_utf16().collect()),
        (_, Some(Marker::Utf16(units))) => Some(units),
        _ => None,
    }
}

/// `typeof v === 'number'`: its value, a `$num` marker's too.
pub fn num(v: &Value) -> Option<f64> {
    match (v, marker(v)) {
        (Value::Number(n), _) => n.as_f64(),
        (_, Some(Marker::Num(n))) => Some(n),
        _ => None,
    }
}

/// A plain object's entries, a marker-shaped one's (`$object`) too; `None` for anything else.
pub fn entries(v: &Value) -> Option<&serde_json::Map<String, Value>> {
    match marker(v) {
        Some(Marker::Object(map)) => Some(map),
        Some(_) => None,
        None => v.as_object(),
    }
}

/// A JS string of UTF-16 units: a plain string, or its marker with a lone surrogate.
pub fn string(units: &[u16]) -> Value {
    ::js_json::string(units)
}

/// A JS string as Node writes it to a terminal or a file: a lone surrogate as U+FFFD.
pub fn lossy(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        _ => units(v).map(|u| String::from_utf16_lossy(&u)),
    }
}

/// Whether every number and key of `value` round-trips through JavaScript unchanged.
pub fn plain(value: &Value) -> bool {
    const SAFE: u64 = (1 << 53) - 1;
    let safe = |v: &Value| match v {
        Value::Number(n) => {
            n.as_u64().is_some_and(|n| n <= SAFE)
                || n.as_i64().is_some_and(|n| n.unsigned_abs() <= SAFE)
        }
        Value::Array(items) => items.iter().all(plain),
        Value::Object(map) => map.values().all(plain),
        _ => true,
    };
    ordered(value) && safe(value)
}

/// Whether JavaScript keeps every key of `value` in its order and as a plain key: none is an
/// array index (JS puts those first) or `__proto__`.
pub fn ordered(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().all(ordered),
        Value::Object(map) => map.iter().all(|(k, v)| {
            let index = !k.is_empty()
                && k.bytes().all(|b| b.is_ascii_digit())
                && (k == "0" || !k.starts_with('0'));
            !index && k != "__proto__" && ordered(v)
        }),
        _ => true,
    }
}

/// `/\n([ \t]+)\S/.exec(text)?.[1]`: the first indented line's indent.
pub fn indent_of(text: &str) -> Option<&str> {
    // JavaScript's \s, which \S excludes.
    let space = |c: char| {
        matches!(
            c,
            '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
    };
    text.match_indices('\n').find_map(|(at, _)| {
        let rest = &text[at + 1..];
        let run = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        let next = rest[run..].chars().next()?;
        (run > 0 && !space(next)).then(|| &rest[..run])
    })
}

/// An object's keys in the order JavaScript keeps them: array indices first, ascending, then the
/// rest as inserted.
pub fn object_order(map: serde_json::Map<String, Value>) -> serde_json::Map<String, Value> {
    let index = |k: &str| {
        (!k.is_empty()
            && k.bytes().all(|b| b.is_ascii_digit())
            && (k == "0" || !k.starts_with('0')))
        .then(|| k.parse::<u64>().ok().filter(|n| *n < u64::from(u32::MAX)))
        .flatten()
    };
    if map.keys().all(|k| index(k).is_none()) {
        return map;
    }
    let mut entries: Vec<(String, Value)> = map.into_iter().collect();
    // A stable sort: the indices to the front by value, the rest in their order.
    entries.sort_by_key(|(k, _)| index(k).map_or((1, 0), |n| (0, n)));
    entries.into_iter().collect()
}

/// `value` as `JSON.parse` builds it: every object's keys in JavaScript's order (object_order).
pub fn as_js(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(as_js).collect()),
        Value::Object(map) => Value::Object(object_order(
            map.iter().map(|(k, v)| (k.clone(), as_js(v))).collect(),
        )),
        other => other.clone(),
    }
}

/// JSON.stringify(value).
pub fn compact(value: &Value) -> String {
    stringify(value, "")
}

/// JSON.stringify(value, null, 2).
pub fn pretty(value: &Value) -> String {
    stringify(value, "  ")
}

/// `Number(text)`: blank is 0; a decimal, Infinity, or a 0x, 0o or 0b literal; anything else NaN.
pub fn number_of(text: &str) -> f64 {
    let t = crate::shared::formats::schema::js_trim(text);
    let radix = |digits: &str, r: u32| {
        let width = r.trailing_zeros() as usize;
        let mut bits = String::new();
        for c in digits.chars() {
            let Some(d) = c.to_digit(r) else {
                return f64::NAN;
            };
            bits.push_str(&format!("{d:0width$b}"));
        }
        if digits.is_empty() {
            return f64::NAN;
        }
        binary(bits.trim_start_matches('0'))
    };
    match t {
        "" => 0.0,
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        _ => match t.get(..2) {
            Some("0x" | "0X") => radix(&t[2..], 16),
            Some("0o" | "0O") => radix(&t[2..], 8),
            Some("0b" | "0B") => radix(&t[2..], 2),
            _ if t.bytes().all(|b| b"0123456789.eE+-".contains(&b)) => {
                t.parse().unwrap_or(f64::NAN)
            }
            _ => f64::NAN,
        },
    }
}

/// A binary integer (no leading zeros) as the nearest f64, ties to even, as a JS literal reads it.
fn binary(bits: &str) -> f64 {
    if bits.len() <= 64 {
        return u64::from_str_radix(bits, 2).map_or(0.0, |n| n as f64);
    }
    let head = u64::from_str_radix(&bits[..53], 2).unwrap_or(0);
    let (half, rest) = (bits.as_bytes()[53] == b'1', bits[54..].contains('1'));
    let up = half && (rest || head & 1 == 1);
    let mantissa = (head + u64::from(up)) as f64;
    let shift = (bits.len() - 53) as i32;
    if shift > 1100 {
        return f64::INFINITY;
    }
    mantissa * 2f64.powi(shift)
}

/// `Number(x)` of a JSON value: ToPrimitive (an array joined, an object `[object Object]`), then
/// ToNumber.
pub fn number_value(value: &Value) -> f64 {
    fn text(value: &Value) -> String {
        match value {
            Value::Null => String::new(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => number_text(n.as_f64().unwrap_or(f64::NAN)),
            Value::String(s) => s.clone(),
            Value::Array(items) => items
                .iter()
                .map(|v| if v.is_null() { String::new() } else { text(v) })
                .collect::<Vec<_>>()
                .join(","),
            Value::Object(_) => "[object Object]".into(),
        }
    }
    match value {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        _ => number_of(&text(value)),
    }
}

/// `String(x)` of a number.
pub fn number_text(x: f64) -> String {
    number_to_string(x)
}

/// A JS number as a JSON value: an integer when it is one, so the printer gives JS's text.
pub fn number(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 9_007_199_254_740_992.0 {
        Value::from(x as i64)
    } else {
        serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
    }
}

/// Each of `keys` that `from` has, set on `to`.
pub fn copy_keys(from: &Value, to: &mut Value, keys: &[&str]) {
    for key in keys {
        if let Some(v) = from.get(*key) {
            to[*key] = v.clone();
        }
    }
}

/// `value` with every number as JavaScript holds it (`1.0` as `1`), for a value compared or kept.
pub fn normalize(value: &Value) -> Value {
    match value {
        Value::Number(n) if n.as_i64().is_none_or(|i| i.unsigned_abs() >= 1 << 53) => {
            number(n.as_f64().unwrap_or(f64::NAN))
        }
        Value::Array(items) => Value::Array(items.iter().map(normalize).collect()),
        Value::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), normalize(v))).collect())
        }
        other => other.clone(),
    }
}

/// `JSON.stringify(value, null, gap)`; a gap past ten characters is cut to ten, as JS cuts it.
pub fn stringify(value: &Value, gap: &str) -> String {
    let gap: String = gap.chars().take(10).collect();
    let mut out = String::new();
    write(value, &gap, "", &mut out);
    out
}

fn write(value: &Value, gap: &str, indent: &str, out: &mut String) {
    match marker(value) {
        Some(Marker::Utf16(units)) => quote_units(&units, out),
        // JSON.stringify writes -0 as 0, the others as null.
        Some(Marker::Num(n)) => out.push_str(if n == 0.0 { "0" } else { "null" }),
        Some(Marker::Undefined) => out.push_str("null"),
        Some(Marker::Object(map)) => write_plain(&Value::Object(map.clone()), gap, indent, out),
        None => write_plain(value, gap, indent, out),
    }
}

/// `write` of a value that is no marker, its items as `write` writes them.
fn write_plain(value: &Value, gap: &str, indent: &str, out: &mut String) {
    let undefined = |v: &Value| matches!(marker(v), Some(Marker::Undefined));
    let inner = format!("{indent}{gap}");
    let (open, close, items): (char, char, Vec<(Option<&String>, &Value)>) = match value {
        Value::Array(items) => ('[', ']', items.iter().map(|v| (None, v)).collect()),
        // An undefined property is left out.
        Value::Object(map) => (
            '{',
            '}',
            map.iter()
                .filter(|(_, v)| !undefined(v))
                .map(|(k, v)| (Some(k), v))
                .collect(),
        ),
        Value::String(s) => return quote(s, out),
        Value::Number(n) => return out.push_str(&number_to_string(n.as_f64().unwrap_or(f64::NAN))),
        other => return out.push_str(&other.to_string()),
    };
    out.push(open);
    if items.is_empty() {
        return out.push(close);
    }
    for (i, (key, item)) in items.into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        if !gap.is_empty() {
            out.push('\n');
            out.push_str(&inner);
        }
        if let Some(key) = key {
            if key.contains(KEY_ESC) {
                quote_units(&key_units(key), out);
            } else {
                quote(key, out);
            }
            out.push_str(if gap.is_empty() { ":" } else { ": " });
        }
        write(item, gap, &inner, out);
    }
    if !gap.is_empty() {
        out.push('\n');
        out.push_str(indent);
    }
    out.push(close);
}

/// QuoteJSONString: `"` and the backslash escaped, the short escapes, other controls as `\u00xx`.
fn quote(text: &str, out: &mut String) {
    out.push('"');
    text.chars().for_each(|c| quote_char(c, out));
    out.push('"');
}

/// QuoteJSONString of UTF-16 units: a lone surrogate as its `\udxxx` escape.
fn quote_units(units: &[u16], out: &mut String) {
    out.push('"');
    for c in char::decode_utf16(units.iter().copied()) {
        match c {
            Ok(c) => quote_char(c, out),
            Err(e) => out.push_str(&format!("\\u{:04x}", e.unpaired_surrogate())),
        }
    }
    out.push('"');
}

fn quote_char(c: char, out: &mut String) {
    match c {
        '"' => out.push_str("\\\""),
        '\\' => out.push_str("\\\\"),
        '\u{8}' => out.push_str("\\b"),
        '\u{c}' => out.push_str("\\f"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
        c => out.push(c),
    }
}

/// x.toFixed(places): the exact decimal value, rounded half up; `String(x)` past 1e21 or not finite.
pub fn to_fixed(x: f64, places: usize) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return number_text(x);
    }
    // Rust prints a double's exact decimal expansion given enough places.
    let exact = format!("{:.1100}", x.abs());
    let (whole, fraction) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut digits: Vec<u8> = format!("{whole}{}", &fraction[..places]).into_bytes();
    if fraction.as_bytes()[places] >= b'5' {
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i -= 1;
            if digits[i] == b'9' {
                digits[i] = b'0';
            } else {
                digits[i] += 1;
                break;
            }
        }
    }
    let digits = String::from_utf8(digits).unwrap_or_default();
    let (int, frac) = digits.split_at(digits.len() - places);
    let sign = if x < 0.0 { "-" } else { "" };
    if places == 0 {
        format!("{sign}{int}")
    } else {
        format!("{sign}{int}.{frac}")
    }
}

/// lib/format.ts usd: a dollar sign and the value, to places when given.
pub fn usd(x: f64, places: Option<usize>) -> String {
    let shown = match places {
        None => number_to_string(x),
        Some(p) => to_fixed(x, p),
    };
    format!("${shown}")
}

/// JavaScript's falsiness of a JSON value.
pub fn falsy(v: &Value) -> bool {
    !truthy(v)
}

/// JavaScript's truthiness of a JSON value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        _ => true,
    }
}

#[cfg(test)]
mod markers {
    use super::*;
    use serde_json::json;

    #[test]
    fn writes_what_parse_js_holds_as_js_does() {
        let text = r#"{"a":"\ud800x","n":1e400,"m":{"$num":"NaN"},"l":[-0]}"#;
        let v = parse_js(text).unwrap();
        assert_eq!(units(&v["a"]), Some(vec![0xd800, 0x78]));
        assert_eq!(lossy(&v["a"]).unwrap(), "\u{fffd}x");
        assert_eq!(
            compact(&v),
            r#"{"a":"\ud800x","n":null,"m":{"$num":"NaN"},"l":[0]}"#
        );
        let mut o = v.as_object().unwrap().clone();
        o.insert("u".into(), ::js_json::undefined());
        o.insert("w".into(), json!([::js_json::undefined()]));
        assert!(compact(&Value::Object(o)).ends_with(r#""l":[0],"w":[null]}"#));
        assert_eq!(parse(r#"{"$num":"NaN"}"#), None);
    }
}

#[cfg(test)]
mod twin_js {
    /// The fuzz twin of `parse_js` and the writers: `JS_TWIN=<cases.jsonl>`, each
    /// `[text, JSON.stringify(JSON.parse(text)), JSON.stringify(.., null, 2)]`, nulls where it throws.
    #[test]
    #[ignore]
    fn twin_js_against_node() {
        let path = std::env::var("JS_TWIN").unwrap();
        let (mut ok, mut bad) = (0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (text, want, pretty): (String, Option<String>, Option<String>) =
                serde_json::from_str(line).unwrap();
            let got = super::parse_js(&text);
            let deep =
                got.is_none() && text.bytes().filter(|c| matches!(c, b'[' | b'{')).count() >= 2000;
            if deep
                || (got.as_ref().map(super::compact) == want
                    && got.as_ref().map(super::pretty) == pretty)
            {
                ok += 1;
            } else {
                bad.push(format!("{text:?}: rust {got:?} node {want:?}"));
            }
        }
        eprintln!("{}", serde_json::json!({"ok": ok, "bad": bad.len()}));
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(20)]);
    }
}

#[cfg(test)]
mod twin {
    /// The fuzz twin: `JSON_TWIN=<cases.jsonl>`, each `[text, JSON.stringify(JSON.parse(text)) or null]`.
    #[test]
    #[ignore]
    fn twin_against_node() {
        let path = std::env::var("JSON_TWIN").unwrap();
        let (mut ok, mut doubt, mut bad) = (0, 0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (text, want): (String, Option<String>) = serde_json::from_str(line).unwrap();
            match (super::parse(&text), &want) {
                (None, _) => doubt += 1,
                (Some(got), want) if got.as_ref().map(super::compact) == *want => ok += 1,
                (Some(got), want) => bad.push(format!("{text:?}: rust {got:?} node {want:?}")),
            }
        }
        eprintln!(
            "{}",
            serde_json::json!({"ok": ok, "doubt": doubt, "bad": bad.len()})
        );
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(20)]);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn number_reads_radix_literals_as_js_does() {
        use super::number_of;
        assert_eq!(number_of("0x1F"), 31.0);
        assert_eq!(number_of(" 0b101 "), 5.0);
        assert_eq!(number_of("0o17"), 15.0);
        assert!(
            number_of("0x").is_nan() && number_of("-0x1").is_nan() && number_of("0x1g").is_nan()
        );
        // 2^53 + 1 rounds to even, 2^53 + 3 up.
        assert_eq!(number_of("0x20000000000001"), 9_007_199_254_740_992.0);
        assert_eq!(number_of("0x20000000000003"), 9_007_199_254_740_996.0);
        assert_eq!(number_of("0x100000000000000000001"), 2f64.powi(80));
        assert_eq!(number_of(&format!("0x{}", "f".repeat(300))), f64::INFINITY);
    }

    use super::*;
    use serde_json::json;

    #[test]
    fn writes_as_json_stringify_does() {
        let text =
            "{\"a\":[1,{\"b\":\"x\\\"\u{5c}u0001\\n\"}],\"c\":{},\"d\":[],\"e\":null,\"f\":-3}";
        let v: Value = serde_json::from_str(text).unwrap();
        assert!(plain(&v));
        assert_eq!(stringify(&v, ""), text);
        let pretty = "{\n  \"a\": [\n    1,\n    {\n      \"b\": \"x\\\"\u{5c}u0001\\n\"\n    }\n  ],\n  \"c\": {},\n  \"d\": [],\n  \"e\": null,\n  \"f\": -3\n}";
        assert_eq!(stringify(&v, "  "), pretty);
        let plain_text = |t: &str| plain(&serde_json::from_str(t).unwrap());
        assert!(!plain_text("{\"a\":1.5}"));
        assert!(!plain_text("{\"1\":1}"));
        assert!(plain_text("{\"01\":1}"));
        assert_eq!(indent_of("{\n\n\t\"a\": 1\n}"), Some("\t"));
        assert_eq!(indent_of("{}"), None);
        assert_eq!(parse("[1,"), Some(None));
        assert_eq!(parse("[1e400]"), None);
        assert_eq!(parse("[\"\\ud800\"]"), None);
        assert_eq!(parse("[\"\\ud\u{e9}\""), Some(None));
        assert_eq!(
            parse("{\"__proto__\":1.0,\"n\":12345678901234567890}"),
            Some(Some(json!({"__proto__": 1, "n": 1.2345678901234567e19})))
        );
    }

    #[test]
    fn prints_as_js() {
        let v = json!({"a": [1, 2.5, 1e-7, {}], "b": {"c": []}, "d": 0.000012});
        assert_eq!(
            compact(&v),
            r#"{"a":[1,2.5,1e-7,{}],"b":{"c":[]},"d":0.000012}"#
        );
        assert_eq!(
            pretty(&json!({"a": [1], "b": {}})),
            "{\n  \"a\": [\n    1\n  ],\n  \"b\": {}\n}"
        );
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(1.005, 2), "1.00");
        assert_eq!(to_fixed(9.995, 2), "9.99");
        assert_eq!(to_fixed(0.0, 4), "0.0000");
        assert_eq!(to_fixed(99.999, 2), "100.00");
        assert_eq!(to_fixed(-0.0001, 2), "-0.00");
        assert_eq!(compact(&number(3.0)), "3");
        assert_eq!(normalize(&json!([1.0, 2.5])), json!([1, 2.5]));
        assert!(ordered(&json!({"a": [1.5, "x"]})));
        assert!(!ordered(&json!({"a": {"2": 1}})));
        assert!(!plain(&json!({"a": 1.5})));
        assert_eq!(usd(0.5, Some(2)), "$0.50");
        for (text, n) in [
            (" 2 ", 2.0),
            ("", 0.0),
            ("0x1f", 31.0),
            ("1e1", 10.0),
            ("+.5", 0.5),
            ("2.", 2.0),
        ] {
            assert_eq!(number_of(text), n, "{text}");
        }
        for odd in [".", "e5", "1e", "inf", "NaN", "0x", "1_0", "--1"] {
            assert!(number_of(odd).is_nan(), "{odd}");
        }
    }
}
