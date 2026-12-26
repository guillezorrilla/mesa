//! schema/yaml-1.1 (bool.js, int.js, float.js, merge.js, timestamp.js): a plain scalar's value in
//! a `%YAML 1.1` document, the schema's default tags tested in its order. `Err` names what this
//! port does not build: a timestamp (a Date). A merge key `<<` reads as a string here and is merged
//! where it is a map's key (document.rs `merge_sources`).

#![forbid(unsafe_code)]

use crate::nodes::Value;

/// The yaml-1.1 schema's tag for plain `s`, resolved: `Ok(None)` for a string.
pub(crate) fn resolve(s: &str) -> Result<Option<Value>, String> {
    let (sign, rest) = match s.as_bytes().first() {
        Some(b'-') => (Some('-'), &s[1..]),
        Some(b'+') => (Some('+'), &s[1..]),
        _ => (None, s),
    };
    let only = |t: &str, ok: fn(u8) -> bool| !t.is_empty() && t.bytes().all(ok);
    let digit_ = |b: u8| b.is_ascii_digit() || b == b'_';
    // [0-9][0-9_]*
    let whole =
        |t: &str| t.as_bytes().first().is_some_and(u8::is_ascii_digit) && t.bytes().all(digit_);
    let int = |body: &str, radix: u32| -> Value {
        let n = parse_int(&body.replace('_', ""), radix);
        Value::Num(if sign == Some('-') { -n } else { n })
    };
    Ok(Some(match s {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        "Y" | "y" | "yes" | "Yes" | "YES" | "true" | "True" | "TRUE" | "on" | "On" | "ON" => {
            Value::Bool(true)
        }
        "N" | "n" | "no" | "No" | "NO" | "false" | "False" | "FALSE" | "off" | "Off" | "OFF" => {
            Value::Bool(false)
        }
        _ if rest
            .strip_prefix("0b")
            .is_some_and(|r| only(r, |b| matches!(b, b'0' | b'1' | b'_'))) =>
        {
            int(&rest[2..], 2)
        }
        _ if rest
            .strip_prefix('0')
            .is_some_and(|r| only(r, |b| matches!(b, b'0'..=b'7' | b'_'))) =>
        {
            int(&rest[1..], 8)
        }
        _ if whole(rest) => int(rest, 10),
        _ if rest
            .strip_prefix("0x")
            .is_some_and(|r| only(r, |b| b.is_ascii_hexdigit() || b == b'_')) =>
        {
            int(&rest[2..], 16)
        }
        ".nan" | ".NaN" | ".NAN" => Value::Num(f64::NAN),
        _ if matches!(rest, ".inf" | ".Inf" | ".INF") => Value::Num(if sign == Some('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        }),
        _ if float_exp(rest) || float(rest) => Value::Num(parse_float(&s.replace('_', ""))),
        _ if time(rest, false) || time(rest, true) => {
            let n = rest
                .replace('_', "")
                .split(':')
                .fold(0.0, |n, p| n * 60.0 + parse_float(p));
            Value::Num(if sign == Some('-') { -n } else { n })
        }
        _ if crate::scalar::is_timestamp(s) => {
            Value::Date(crate::scalar::timestamp(s).unwrap_or(f64::NAN))
        }
        _ => return Ok(None),
    }))
}

/// `(?:[0-9][0-9_]*)?` then `(?:\.[0-9_]*)?` for floatExp, `\.[0-9_]*` for float: the rest after it.
fn mantissa(t: &str, dot_required: bool) -> Option<&str> {
    let b = t.as_bytes();
    let mut i = 0;
    if b.first().is_some_and(u8::is_ascii_digit) {
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'_') {
            i += 1;
        }
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'_') {
            i += 1;
        }
    } else if dot_required {
        return None;
    }
    Some(&t[i..])
}

/// floatExp's test, past its sign: `^(?:[0-9][0-9_]*)?(?:\.[0-9_]*)?[eE][-+]?[0-9]+$`.
fn float_exp(t: &str) -> bool {
    mantissa(t, false)
        .and_then(|r| r.strip_prefix(['e', 'E']))
        .map(|r| r.strip_prefix(['-', '+']).unwrap_or(r))
        .is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
}

/// float's test, past its sign: `^(?:[0-9][0-9_]*)?\.[0-9_]*$`.
fn float(t: &str) -> bool {
    mantissa(t, true).is_some_and(str::is_empty)
}

/// intTime's (`[0-9][0-9_]*(?::[0-5]?[0-9])+`) or floatTime's (then `\.[0-9_]*`) test, past the sign.
fn time(t: &str, fraction: bool) -> bool {
    let t = if fraction {
        match t.split_once('.') {
            Some((head, f)) if f.bytes().all(|b| b.is_ascii_digit() || b == b'_') => head,
            _ => return false,
        }
    } else {
        t
    };
    let mut parts = t.split(':');
    let first = parts.next().unwrap_or_default();
    let rest: Vec<&str> = parts.collect();
    first.as_bytes().first().is_some_and(u8::is_ascii_digit)
        && first.bytes().all(|b| b.is_ascii_digit() || b == b'_')
        && !rest.is_empty()
        && rest.iter().all(|p| {
            let b = p.as_bytes();
            match b {
                [d] => d.is_ascii_digit(),
                [h, d] => (b'0'..=b'5').contains(h) && d.is_ascii_digit(),
                _ => false,
            }
        })
}

/// `parseInt(digits, radix)`: NaN for none.
fn parse_int(digits: &str, radix: u32) -> f64 {
    if digits.is_empty() {
        return f64::NAN;
    }
    if radix == 10 {
        return digits.parse().unwrap_or(f64::NAN);
    }
    // shortcut: past 128 bits the digits are summed in f64, which can round apart from V8.
    match u128::from_str_radix(digits, radix) {
        Ok(n) => n as f64,
        Err(_) => digits.chars().fold(0.0, |acc, ch| {
            acc * f64::from(radix) + f64::from(ch.to_digit(radix).unwrap_or(0))
        }),
    }
}

/// `parseFloat(t)` (or `Number(t)` of a sexagesimal part) of a sign, digits, a dot and an
/// exponent: NaN where the mantissa has no digit.
fn parse_float(t: &str) -> f64 {
    let (neg, body) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let (m, e) = body.split_once(['e', 'E']).unwrap_or((body, ""));
    let (int, frac) = m.split_once('.').unwrap_or((m, ""));
    if int.is_empty() && frac.is_empty() {
        return f64::NAN;
    }
    let int = if int.is_empty() { "0" } else { int };
    let frac = if frac.is_empty() { "0" } else { frac };
    let text = if e.is_empty() {
        format!("{int}.{frac}")
    } else {
        format!("{int}.{frac}e{e}")
    };
    let n: f64 = text.parse().unwrap_or(f64::NAN);
    if neg { -n } else { n }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(s: &str) -> f64 {
        match resolve(s) {
            Ok(Some(Value::Num(n))) => n,
            other => panic!("{s}: {other:?}"),
        }
    }

    #[test]
    fn reads_what_the_yaml_1_1_schema_reads() {
        assert_eq!(resolve("yes"), Ok(Some(Value::Bool(true))));
        assert_eq!(resolve("Off"), Ok(Some(Value::Bool(false))));
        assert_eq!(num("010"), 8.0);
        assert_eq!(num("0b1_01"), 5.0);
        assert_eq!(num("-0x1F"), -31.0);
        assert_eq!(num("1_000"), 1000.0);
        assert_eq!(num("190:20:30"), 685_230.0);
        assert_eq!(num("1:30.5"), 90.5);
        assert_eq!(num("1.e2"), 100.0);
        assert!(num(".").is_nan());
        assert!(num("0_").is_nan());
        assert_eq!(resolve("08"), Ok(Some(Value::Num(8.0))));
        assert_eq!(resolve("0o17"), Ok(None));
        // merge.js's key: a string here, merged where it is a map's key (document.rs).
        assert!(matches!(resolve("<<"), Ok(None)));
        assert_eq!(
            resolve("2001-12-14"),
            Ok(Some(Value::Date(1_008_288_000_000.0)))
        );
        assert_eq!(resolve("1:60"), Ok(None));
    }

    #[test]
    fn merge_keys_as_merge_js() {
        let js = |s: &str| {
            crate::parse_document(s)
                .to_js()
                .map(|v| v.to_value().to_string())
        };
        let doc = "%YAML 1.1\n---\nb: &b {a: 1, c: 2}\nm:\n  a: 0\n  <<: [*b, {d: 4}]\n  c: 3\n";
        assert_eq!(
            js(doc).unwrap(),
            r#"{"b":{"a":1,"c":2},"m":{"a":0,"c":3,"d":4}}"#
        );
        assert!(
            crate::parse_document("%YAML 1.1\n---\n<<: 1\n<<: {}\n")
                .errors
                .is_empty()
        );
        assert!(matches!(
            js("%YAML 1.1\n---\n<<: 5\n"),
            Err(crate::ToJsError::Error(_))
        ));
        // A map merged into itself ends at yaml's alias count, as JS does.
        assert!(matches!(
            js("%YAML 1.1\n---\ns: &s {<<: *s}\n"),
            Err(crate::ToJsError::Reference(_))
        ));
        assert_eq!(js("%YAML 1.1\n---\nv: <<\n").unwrap(), r#"{"v":"<<"}"#);
        assert_eq!(
            js("%YAML 1.1\n---\nb: &b {[1, ~]: 2, {a: 1}: 3}\nm: {<<: *b}\n").unwrap(),
            r#"{"b":{"[ 1, ~ ]":2,"{ a: 1 }":3},"m":{"1,":2,"[object Object]":3}}"#
        );
        assert_eq!(
            js("%YAML 1.1\n---\nt: 0099-1-1 1:2:3.5 +5\nb: !!binary aGk-\no: !!omap [a: 1]\ns: !!set {x}\np: !!pairs [a: 1, a: 2]\n").unwrap(),
            r#"{"t":{"$date":"1998-12-31T20:02:03.500Z"},"b":{"$buffer":[104,105,62]},"o":{"$map":[["a",1]]},"s":{"$set":["x"]},"p":[{"a":1},{"a":2}]}"#
        );
        assert!(matches!(
            js("o: !!omap [&x [1]: 1, *x : 2]\n"),
            Err(crate::ToJsError::Error(_))
        ));
        // A !!set source: each item destructured as an entry, undefined past its end.
        assert_eq!(
            js("%YAML 1.1\n---\nc: &c !!set {m, ab, [1, 2]}\nk: {<<: *c}\n").unwrap(),
            r#"{"c":{"$set":["m","ab",[1,2]]},"k":{"1":2,"m":{"$undefined":true},"a":"b"}}"#
        );
        assert_eq!(
            js("%YAML 1.1\n---\nc: &c !!set {1}\nk: {<<: *c}\n"),
            Err(crate::ToJsError::Error(".for is not iterable".into()))
        );
        // YAML 1.2: a key like any other.
        assert_eq!(js("<<: 1\n").unwrap(), r#"{"<<":1}"#);
    }
}
