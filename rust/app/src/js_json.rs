//! JSON.stringify of a value whose numbers are JS doubles: each number printed as
//! Number.prototype.toString prints it (serde_json would print 1.0 or 1e-7 its own way), compact or
//! with JSON.stringify(v, null, 2)'s indent; and toFixed.

use serde_json::Value;

use cli_help::js::number_to_string;

/// JSON.stringify(value).
pub fn compact(value: &Value) -> String {
    let mut out = String::new();
    write(value, None, 0, &mut out);
    out
}

/// JSON.stringify(value, null, 2).
pub fn pretty(value: &Value) -> String {
    let mut out = String::new();
    write(value, Some(2), 0, &mut out);
    out
}

/// A JS number as a JSON value: an integer when it is one, so either printer gives JS's text.
pub fn number(x: f64) -> Value {
    if x.fract() == 0.0 && x.abs() < 9_007_199_254_740_992.0 {
        Value::from(x as i64)
    } else {
        serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
    }
}

fn write(value: &Value, indent: Option<usize>, depth: usize, out: &mut String) {
    let pad = |out: &mut String, depth: usize| {
        if let Some(n) = indent {
            out.push('\n');
            out.push_str(&" ".repeat(n * depth));
        }
    };
    match value {
        Value::Number(n) => out.push_str(&number_to_string(n.as_f64().unwrap_or(f64::NAN))),
        Value::Array(items) if !items.is_empty() => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                pad(out, depth + 1);
                write(item, indent, depth + 1, out);
            }
            pad(out, depth);
            out.push(']');
        }
        Value::Object(fields) if !fields.is_empty() => {
            out.push('{');
            for (i, (key, item)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                pad(out, depth + 1);
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                if indent.is_some() {
                    out.push(' ');
                }
                write(item, indent, depth + 1, out);
            }
            pad(out, depth);
            out.push('}');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// x.toFixed(places) for a finite x below 1e21: the exact decimal value, rounded half up.
pub fn to_fixed(x: f64, places: usize) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
        assert_eq!(usd(0.5, Some(2)), "$0.50");
    }
}
