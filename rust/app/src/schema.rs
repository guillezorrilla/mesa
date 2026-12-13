//! The parts of zod core's schemas use, for the front door's validators: a value either passes as
//! zod parses it (its output, keys in the shape's order, defaults filled in) or is `None`, and the
//! original reports the issue in its own words.

use serde_json::{Map, Value, json};

/// One field's schema.
pub enum S {
    Bool,
    /// `z.number()` within bounds, `int` for `.int()`.
    Num {
        min: f64,
        max: f64,
        int: bool,
    },
    Enum(&'static [&'static str]),
    /// `z.string()`, `trim` before `min` and `max` (length in UTF-16 units) as `.trim()` does.
    Text {
        trim: bool,
        min: usize,
        max: usize,
    },
    /// `z.string()` that `isAbsolute` (posix) passes.
    AbsPath,
    /// `z.iso.datetime()`.
    Time,
    /// `z.string().regex(re)`, the regex as a test.
    Matches(fn(&str) -> bool),
    List(Box<S>),
    /// `z.record(z.string(), S)`.
    Record(Box<S>),
    /// `z.strictObject(fields)`; a field that is not `Opt`, `Default` or `Prefault` is required.
    Object(Vec<(&'static str, S)>),
    /// `z.object(fields)`: as `Object`, a key it does not know dropped.
    Strip(Vec<(&'static str, S)>),
    /// `.optional()`: may be missing, and then stays missing.
    Opt(Box<S>),
    /// A missing field takes this value (`.default`), or `{}` parsed (`.prefault({})`).
    Default(Box<S>, Value),
    Prefault(Box<S>),
    /// Only this exact value or none: a shape this port leaves to the original.
    Only(Value),
    /// `.nullable()`.
    Nullable(Box<S>),
    /// `z.string().trim()` then a test of the trimmed text, which is the output.
    TrimMatches(fn(&str) -> bool),
    /// `z.record(key, S)`: each key passes the test.
    KeyRecord(fn(&str) -> bool, Box<S>),
    /// `z.array(S).min(1)`.
    NonEmpty(Box<S>),
    /// `z.union`: the first option that passes.
    Union(Vec<S>),
}

pub use S::*;

pub fn text() -> S {
    Text {
        trim: false,
        min: 0,
        max: usize::MAX,
    }
}
pub fn num(min: f64, max: f64) -> S {
    Num {
        min,
        max,
        int: false,
    }
}
pub fn int(min: f64, max: f64) -> S {
    Num {
        min,
        max,
        int: true,
    }
}
pub fn list(s: S) -> S {
    List(Box::new(s))
}
pub fn record(s: S) -> S {
    Record(Box::new(s))
}
pub fn obj(fields: Vec<(&'static str, S)>) -> S {
    Object(fields)
}
pub fn opt(s: S) -> S {
    Opt(Box::new(s))
}
pub fn def(s: S, v: Value) -> S {
    Default(Box::new(s), v)
}
pub fn pre(s: S) -> S {
    Prefault(Box::new(s))
}
pub fn empty_list() -> S {
    Default(Box::new(Only(json!([]))), json!([]))
}

/// `value` (`None`: missing) parsed by `s`: `Some(None)` when it may stay missing.
pub fn parse(s: &S, value: Option<&Value>) -> Option<Option<Value>> {
    let Some(value) = value else {
        return match s {
            Default(_, d) => Some(Some(d.clone())),
            Prefault(inner) => parse(inner, Some(&json!({}))),
            Opt(_) => Some(None),
            _ => None,
        };
    };
    let out = match s {
        Default(inner, _) | Prefault(inner) | Opt(inner) => return parse(inner, Some(value)),
        Bool => value.as_bool().map(Value::Bool),
        Num { min, max, int } => {
            let n = value.as_f64().filter(|n| n.is_finite())?;
            (n >= *min && n <= *max && (!int || n.fract() == 0.0)).then(|| value.clone())
        }
        Enum(options) => options.contains(&value.as_str()?).then(|| value.clone()),
        Text { trim, min, max } => {
            let t = value.as_str()?;
            let t = if *trim {
                t.trim_matches(is_js_space)
            } else {
                t
            };
            let len = t.encode_utf16().count();
            (len >= *min && len <= *max).then(|| Value::String(t.to_owned()))
        }
        AbsPath => value
            .as_str()
            .filter(|p| p.starts_with('/'))
            .map(|_| value.clone()),
        Time => value
            .as_str()
            .filter(|t| iso_datetime(t))
            .map(|_| value.clone()),
        Matches(test) => value.as_str().filter(|t| test(t)).map(|_| value.clone()),
        List(item) => Value::Array(
            value
                .as_array()?
                .iter()
                .map(|v| parse(item, Some(v))?)
                .collect::<Option<Vec<_>>>()?,
        )
        .into(),
        Record(item) => {
            let mut out = Map::new();
            for (k, v) in value.as_object()? {
                out.insert(k.clone(), parse(item, Some(v))??);
            }
            Some(Value::Object(out))
        }
        KeyRecord(key, item) => {
            let mut out = Map::new();
            for (k, v) in value.as_object()? {
                if !key(k) {
                    return None;
                }
                out.insert(k.clone(), parse(item, Some(v))??);
            }
            Some(Value::Object(out))
        }
        NonEmpty(item) => match parse(item, Some(value))? {
            Some(Value::Array(a)) if !a.is_empty() => Some(Value::Array(a)),
            _ => None,
        },
        Nullable(_) if value.is_null() => Some(Value::Null),
        Nullable(inner) => return parse(inner, Some(value)),
        TrimMatches(test) => value
            .as_str()
            .map(|t| t.trim_matches(is_js_space))
            .filter(|t| test(t))
            .map(|t| Value::String(t.to_owned())),
        Object(fields) | Strip(fields) => {
            let given = value.as_object()?;
            if matches!(s, Object(_))
                && given
                    .keys()
                    .any(|k| !fields.iter().any(|(name, _)| name == k))
            {
                return None;
            }
            let mut out = Map::new();
            for (name, field) in fields {
                if let Some(v) = parse(field, given.get(*name))? {
                    out.insert((*name).into(), v);
                }
            }
            Some(Value::Object(out))
        }
        Only(expected) => (value == expected).then(|| value.clone()),
        Union(options) => options.iter().find_map(|o| parse(o, Some(value))?),
    };
    out.map(Some)
}

/// `String.prototype.trim`.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// What JS's `String.prototype.trim` removes.
pub fn is_js_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// zod's `z.iso.datetime()`: `YYYY-MM-DDTHH:MM:SS[.fraction]Z` with a real calendar date.
pub fn iso_datetime(s: &str) -> bool {
    let b = s.as_bytes();
    let digits =
        |r: std::ops::Range<usize>| b.get(r).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
    let num =
        |r: std::ops::Range<usize>| s.get(r).and_then(|d| d.parse::<u32>().ok()).unwrap_or(99);
    if b.len() < 20
        || !digits(0..4)
        || b[4] != b'-'
        || !digits(5..7)
        || b[7] != b'-'
        || !digits(8..10)
    {
        return false;
    }
    if b[10] != b'T'
        || !digits(11..13)
        || b[13] != b':'
        || !digits(14..16)
        || b[16] != b':'
        || !digits(17..19)
    {
        return false;
    }
    let (year, month, day) = (num(0..4), num(5..7), num(8..10));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    let fraction_ok = match s[19..].strip_suffix('Z') {
        Some("") => true,
        Some(f) => f
            .strip_prefix('.')
            .is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit())),
        None => false,
    };
    (1..=days).contains(&day)
        && num(11..13) < 24
        && num(14..16) < 60
        && num(17..19) < 60
        && fraction_ok
}

/// `Date.parse` of a time zod's `z.iso.datetime()` passed: V8 keeps three fraction digits.
pub fn iso_ms(s: &str) -> Option<i64> {
    if !iso_datetime(s) {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let days = crate::daily::days_from_civil(n(0..4)?, n(5..7)?, n(8..10)?);
    let fraction = s[19..s.len() - 1].strip_prefix('.').unwrap_or("");
    let millis = format!("{:0<3}", &fraction[..fraction.len().min(3)])
        .parse::<i64>()
        .ok()?;
    Some(((days * 24 + n(11..13)?) * 60 + n(14..16)?) * 60_000 + n(17..19)? * 1000 + millis)
}

/// `z.iso.datetime({ offset: true })`: Z or `+HH:MM` after the seconds.
pub fn iso_offset(s: &str) -> bool {
    if iso_datetime(s) {
        return true;
    }
    let Some((head, zone)) = s
        .len()
        .checked_sub(6)
        .filter(|&i| s.is_char_boundary(i))
        .map(|i| s.split_at(i))
    else {
        return false;
    };
    let z = zone.as_bytes();
    let offset_ok = (z[0] == b'+' || z[0] == b'-')
        && z[1..3].iter().all(u8::is_ascii_digit)
        && z[3] == b':'
        && z[4..6].iter().all(u8::is_ascii_digit)
        && zone[1..3] < *"24"
        && zone[4..6] < *"60";
    offset_ok && iso_datetime(&format!("{head}Z"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datetimes_as_zod_reads_them() {
        assert!(iso_datetime("2026-12-08T17:46:25.237Z"));
        assert!(iso_datetime("2024-02-29T00:00:00Z"));
        assert!(!iso_datetime("2025-02-29T00:00:00Z"));
        assert!(!iso_datetime("2026-12-08T17:46Z"));
        assert!(!iso_datetime("2026-12-08T24:00:00Z"));
        assert!(!iso_datetime("2026-12-08T17:46:25.Z"));
        assert!(!iso_datetime("2026-12-08T17:46:25+01:00"));
        assert_eq!(iso_ms("1970-01-01T00:00:01.2345Z"), Some(1234));
        assert_eq!(iso_ms("1970-01-01T00:01:00.5Z"), Some(60_500));
        assert_eq!(iso_ms("2026-12-12T00:00:00Z"), Some(1_797_033_600_000));
        assert_eq!(iso_ms("2026-12-12 00:00:00"), None);
        assert!(iso_offset("2026-01-01T00:00:00+05:30"));
        assert!(iso_offset("2026-01-01T00:00:00Z"));
        assert!(!iso_offset("2026-01-01T00:00:00+24:00"));
    }

    #[test]
    fn objects_fill_defaults_in_shape_order_and_refuse_strangers() {
        let s = pre(obj(vec![
            ("a", def(Bool, json!(true))),
            ("b", opt(text())),
            ("c", def(int(0.0, 3.0), json!(0))),
        ]));
        assert_eq!(parse(&s, None), Some(Some(json!({"a": true, "c": 0}))));
        assert_eq!(
            parse(&s, Some(&json!({"c": 2, "b": "x"}))),
            Some(Some(json!({"a": true, "b": "x", "c": 2})))
        );
        assert_eq!(parse(&s, Some(&json!({"c": 4}))), None);
        assert_eq!(parse(&s, Some(&json!({"z": 1}))), None);
        assert_eq!(parse(&obj(vec![("a", text())]), Some(&json!({}))), None);
        assert_eq!(
            parse(
                &Text {
                    trim: true,
                    min: 1,
                    max: 9
                },
                Some(&json!("  "))
            ),
            None
        );
    }
}
