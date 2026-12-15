//! The Rust port of `src/lib/format.ts`: how Mesa shows a number to a person.

#![forbid(unsafe_code)]

use crate::js::{as_number, is_undefined, math_round, number_to_string};
use serde_json::Value;

/// `Number.prototype.toFixed`: the exact value rounded half up (in magnitude) to `digits`
/// places; a RangeError for digits outside 0 to 100; `String(x)` from 1e21 up.
fn to_fixed(x: f64, digits: f64) -> Result<String, String> {
    let f = if digits.is_nan() { 0.0 } else { digits.trunc() };
    if !(0.0..=100.0).contains(&f) {
        return Err("RangeError: toFixed() digits argument must be between 0 and 100".into());
    }
    if x.is_nan() || x.abs() >= 1e21 {
        return Ok(number_to_string(x));
    }
    let f = f as usize;
    // Every f64 below 1e21 has at most 1074 fractional digits: this is its exact expansion.
    let exact = format!("{:.1100}", x.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut d: Vec<u8> = int.bytes().chain(frac.bytes().take(f)).collect();
    if frac.as_bytes().get(f).is_some_and(|next| *next >= b'5') {
        let mut i = d.len();
        while i > 0 && d[i - 1] == b'9' {
            d[i - 1] = b'0';
            i -= 1;
        }
        if i == 0 {
            d.insert(0, b'1')
        } else {
            d[i - 1] += 1
        }
    }
    let text = String::from_utf8_lossy(&d).into_owned();
    let (whole, places) = text.split_at(text.len() - f);
    let sign = if x < 0.0 { "-" } else { "" };
    Ok(if f == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{places}")
    })
}

/// `String(v)`, as a template literal prints a value.
fn js_string(v: &Value) -> String {
    match (v, as_number(v)) {
        _ if is_undefined(v) => "undefined".into(),
        (_, Some(n)) => number_to_string(n),
        (Value::String(s), _) => s.clone(),
        (Value::Array(_) | Value::Object(_), _) => "[object Object]".into(),
        _ => v.to_string(),
    }
}

fn count(n: f64, noun: &str) -> String {
    format!(
        "{} {noun}{}",
        number_to_string(n),
        if n == 1.0 { "" } else { "s" }
    )
}

/// Port of `counted` (`src/lib/format.ts:5`): plural unless `n` is the number 1.
pub fn counted(n: Value, noun: String) -> Result<String, String> {
    let plural = if as_number(&n) == Some(1.0) { "" } else { "s" };
    Ok(format!("{} {noun}{plural}", js_string(&n)))
}

/// `String(n).padStart(2, '0')`.
fn two(n: f64) -> String {
    format!("{:0>2}", number_to_string(n))
}

/// Port of `duration` (`src/lib/format.ts:8`); Rust's `%` on floats is JS's (fmod).
pub fn duration(seconds: f64) -> Result<String, String> {
    let (h, m, s) = (
        (seconds / 3600.0).floor(),
        (seconds / 60.0).floor() % 60.0,
        seconds % 60.0,
    );
    let truthy = |n: f64| n != 0.0 && !n.is_nan();
    Ok(if truthy(h) {
        format!("{}h{}m", number_to_string(h), two(m))
    } else if truthy(m) {
        format!("{}m{}s", number_to_string(m), two(s))
    } else {
        format!("{}s", number_to_string(s))
    })
}

/// Port of `usd` (`src/lib/format.ts:19`).
pub fn usd(value: f64, places: Option<f64>) -> Result<String, String> {
    let digits = match places {
        None => number_to_string(value),
        Some(places) => to_fixed(value, places)?,
    };
    Ok(format!("${digits}"))
}

/// Port of `money` (`src/lib/format.ts:23`): null is Unknown; a non-number has no `toFixed`.
pub fn money(value: Value) -> Result<String, String> {
    match as_number(&value) {
        _ if value.is_null() => Ok("Unknown".into()),
        Some(v) if v > 0.0 && v < 0.005 => Ok("<$0.01".into()),
        Some(v) => usd(v, Some(2.0)),
        None => Err("TypeError: value.toFixed is not a function".into()),
    }
}

/// Port of `excludedNote` (`src/lib/format.ts:27`).
pub fn excluded_note(sessions: f64) -> Result<String, String> {
    Ok(if sessions > 0.0 {
        format!("excludes {}", count(sessions, "session"))
    } else {
        String::new()
    })
}

/// Port of `unreadNote` (`src/lib/format.ts:34`): sessions counted per reason, first seen first.
/// A string iterates as its characters, which have no reason.
pub fn unread_note(unread: Value) -> Result<String, String> {
    let items: Vec<Value> = match unread {
        Value::Array(items) => items,
        Value::String(s) => s.chars().map(|_| Value::Null).collect(),
        _ => return Err("TypeError: unread is not iterable".into()),
    };
    let mut reasons: Vec<(Value, f64)> = Vec::new();
    for item in &items {
        let reason = item
            .get("reason")
            .cloned()
            .unwrap_or_else(crate::js::undefined);
        match reasons.iter_mut().find(|(r, _)| *r == reason) {
            Some((_, n)) => *n += 1.0,
            None => reasons.push((reason, 1.0)),
        }
    }
    let parts: Vec<String> = reasons
        .iter()
        .map(|(r, n)| format!("{} ({})", count(*n, "session"), js_string(r)))
        .collect();
    Ok(if parts.is_empty() {
        String::new()
    } else {
        format!("Not read: {}.", parts.join(", "))
    })
}

/// Port of `listPrice` (`src/lib/format.ts:43`).
pub fn list_price(cost_usd: Option<f64>) -> Result<String, String> {
    Ok(match cost_usd {
        None => String::new(),
        Some(cost) => format!(" (list price {})", usd(cost, Some(4.0))?),
    })
}

/// Port of `odds` (`src/lib/format.ts:47`).
pub fn odds(value: f64) -> Result<String, String> {
    to_fixed(value, 2.0)
}

/// Port of `percent` (`src/lib/format.ts:50`).
pub fn percent(share: f64) -> Result<String, String> {
    Ok(format!("{}%", number_to_string(math_round(share * 100.0))))
}

/// Port of `formatBytes` (`src/lib/format.ts:53`): powers of 1,000, as Finder counts.
pub fn format_bytes(bytes: f64) -> Result<String, String> {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut value, mut unit) = (bytes, 0);
    while value >= 999.95 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    Ok(if unit > 0 {
        format!("{} {}", to_fixed(value, 1.0)?, UNITS[unit])
    } else {
        format!("{} B", number_to_string(value))
    })
}

/// Port of `firstLine` (`src/lib/format.ts:67`): the trimmed text's first line. JS trims the BOM
/// too, and not NEL.
pub fn first_line(text: String) -> Result<String, String> {
    let space = |c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}';
    let line = text
        .trim_matches(space)
        .split('\n')
        .next()
        .unwrap_or_default();
    Ok(line.strip_suffix('\r').unwrap_or(line).to_owned())
}
