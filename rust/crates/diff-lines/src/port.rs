//! The Rust port of `src/git/diff-lines.ts`: a patch's lines read in order, numbered on each side.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

use crate::js;

/// `/^@@ -(\d+)(?:,\d+)? \+(\d+)/`: a hunk header's first old and new line.
fn hunk_start(line: &str) -> Option<(f64, f64)> {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let rest = line.strip_prefix("@@ -")?;
    let n = digits(rest);
    if n == 0 {
        return None;
    }
    let old = rest[..n].parse().ok()?;
    let mut rest = &rest[n..];
    if let Some(r) = rest.strip_prefix(',') {
        let m = digits(r);
        if m > 0 {
            rest = &r[m..];
        }
    }
    let rest = rest.strip_prefix(" +")?;
    let n = digits(rest);
    if n == 0 {
        return None;
    }
    Some((old, rest[..n].parse().ok()?))
}

/// `ToNumber` of a destructured `at` field, as `++` reads it.
fn to_number(v: &Value) -> f64 {
    if js::is_undefined(v) {
        return f64::NAN;
    }
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else {
                t.parse().unwrap_or(f64::NAN)
            }
        }
        _ => js::as_number(v).unwrap_or(f64::NAN),
    }
}

/// Port of `diffLines` (`src/git/diff-lines.ts:23`).
pub fn diff_lines(lines: Vec<String>, at: Value) -> Result<Value, String> {
    if at.is_null() || js::is_undefined(&at) {
        let what = if at.is_null() { "null" } else { "undefined" };
        return Err(format!(
            "TypeError: Cannot destructure property 'old' of 'at' as it is {what}."
        ));
    }
    // A primitive or an array destructures too, every field undefined.
    let field = |k: &str| {
        at.as_object()
            .and_then(|o| o.get(k))
            .cloned()
            .unwrap_or_else(js::undefined)
    };
    let (mut old, mut new) = (field("old"), field("new"));
    let mut in_hunk = field("inHunk");
    // `x++` hands back the number before it, and leaves x a number.
    let bump = |v: &mut Value| {
        let n = to_number(v);
        *v = js::number(n + 1.0);
        js::number(n)
    };
    let mut rows = Vec::with_capacity(lines.len());
    for line in &lines {
        let sign = if truthy(&in_hunk) {
            line.chars().next()
        } else {
            None
        };
        let text = || line.get(1..).unwrap_or_default();
        let row = match sign {
            Some('+') => json!({"kind": "add", "text": text(), "new": bump(&mut new)}),
            Some('-') => json!({"kind": "del", "text": text(), "old": bump(&mut old)}),
            Some(' ') => {
                json!({"kind": "context", "text": text(), "old": bump(&mut old), "new": bump(&mut new)})
            }
            _ => {
                if let Some((o, n)) = hunk_start(line) {
                    in_hunk = json!(true);
                    old = js::number(o);
                    new = js::number(n);
                    json!({"kind": "hunk", "text": line})
                } else {
                    if line.starts_with("diff ") {
                        in_hunk = json!(false);
                    }
                    json!({"kind": "meta", "text": line})
                }
            }
        };
        rows.push(row);
    }
    Ok(json!({"rows": rows, "next": {"old": old, "new": new, "inHunk": in_hunk}}))
}

/// JS `Array.prototype.slice`'s index from a number.
fn slice_index(n: f64, len: usize) -> usize {
    if n.is_nan() {
        return 0;
    }
    let n = n.trunc();
    let len_f = len as f64;
    if n < 0.0 {
        (len_f + n).max(0.0) as usize
    } else {
        n.min(len_f) as usize
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(_) => js::as_number(v).is_some_and(|f| f != 0.0 && !f.is_nan()),
        _ if js::is_undefined(v) => false,
        _ => js::as_number(v).is_none_or(|f| f != 0.0 && !f.is_nan()),
    }
}

/// Port of `noteLines` (`src/git/diff-lines.ts:52`).
pub fn note_lines(rows: Vec<Value>, start: f64, end: f64) -> Result<Value, String> {
    let len = rows.len();
    let (from, to) = (slice_index(start, len), slice_index(end + 1.0, len));
    let new_of = |row: &Value| row.get("new").filter(|v| !js::is_undefined(v)).cloned();
    let numbers: Vec<Value> = if from < to {
        rows[from..to].iter().filter_map(new_of).collect()
    } else {
        Vec::new()
    };
    if !numbers.is_empty() {
        let values: Vec<f64> = numbers.iter().map(to_number).collect();
        let fold = |pick: fn(f64, f64) -> f64, seed: f64| {
            values.iter().fold(seed, |acc, &v| {
                if acc.is_nan() || v.is_nan() {
                    f64::NAN
                } else {
                    pick(acc, v)
                }
            })
        };
        return Ok(
            json!({"line": js::number(fold(f64::min, f64::INFINITY)), "end": js::number(fold(f64::max, f64::NEG_INFINITY))}),
        );
    }
    let numbered = |row: &&Value| row.get("new").is_some_and(truthy);
    let before = slice_index(start, len);
    let after = slice_index(end + 1.0, len);
    let near = rows[..before]
        .iter()
        .rev()
        .find(numbered)
        .or_else(|| rows[after..].iter().find(numbered));
    let value = near
        .and_then(|r| r.get("new"))
        .filter(|v| !v.is_null() && !js::is_undefined(v))
        .cloned()
        .unwrap_or(json!(0));
    Ok(json!({"line": value, "end": value}))
}
