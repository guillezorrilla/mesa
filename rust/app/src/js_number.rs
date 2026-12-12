//! Numbers as JavaScript prints them: `num` gives a JSON number that serde_json writes as
//! `JSON.stringify` does (`None` when the two would differ), `to_fixed` is
//! `Number.prototype.toFixed`.

use serde_json::Value;

/// `String(x)` for a finite double (Number::toString).
pub fn js_string(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let e = format!("{:e}", x.abs());
    let (mantissa, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let k = digits.len() as i64;
    let n = exp.parse::<i64>().unwrap_or(0) + 1;
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let e = n - 1;
        let e = if e < 0 {
            format!("-{}", -e)
        } else {
            format!("+{e}")
        };
        if k == 1 {
            format!("{digits}e{e}")
        } else {
            format!("{}.{}e{e}", &digits[..1], &digits[1..])
        }
    };
    format!("{sign}{body}")
}

/// `x` as a JSON number that prints as JavaScript prints it.
pub fn num(x: f64) -> Option<Value> {
    if !x.is_finite() {
        return None;
    }
    let js = js_string(x);
    if x.fract() == 0.0 && x.abs() < 9_007_199_254_740_992.0 {
        return Some(Value::from(x as i64));
    }
    let value = Value::from(x);
    let printed = value.to_string();
    (printed == js).then_some(value)
}

/// `value` with every number as JavaScript holds it (`1.0` as `1`); `None` when one would print apart.
pub fn normalize(value: &Value) -> Option<Value> {
    Some(match value {
        Value::Number(n) => match n.as_i64() {
            Some(i) if i.unsigned_abs() < 1 << 53 => value.clone(),
            _ => num(n.as_f64()?)?,
        },
        Value::Array(items) => Value::Array(items.iter().map(normalize).collect::<Option<_>>()?),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| Some((k.clone(), normalize(v)?)))
                .collect::<Option<_>>()?,
        ),
        other => other.clone(),
    })
}

/// `x.toFixed(places)`: the exact value rounded half up at `places` decimals.
pub fn to_fixed(x: f64, places: usize) -> String {
    let exact = format!("{:.1100}", x.abs());
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let mut digits: Vec<u8> = format!("{int}{}", &frac[..places]).into_bytes();
    if frac.as_bytes().get(places).is_some_and(|d| *d >= b'5') {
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
    let text = String::from_utf8(digits).unwrap_or_default();
    let (whole, part) = text.split_at(text.len() - places);
    let sign = if x < 0.0 && text.bytes().any(|d| d != b'0') {
        "-"
    } else {
        ""
    };
    if places == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{part}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_as_javascript() {
        assert_eq!(js_string(0.1), "0.1");
        assert_eq!(js_string(1e21), "1e+21");
        assert_eq!(js_string(1.5e-7), "1.5e-7");
        assert_eq!(js_string(0.000001), "0.000001");
        assert_eq!(js_string(123.0), "123");
        assert_eq!(num(1.0).map(|v| v.to_string()).as_deref(), Some("1"));
        assert_eq!(
            num(0.010000000000000009).map(|v| v.to_string()).as_deref(),
            Some("0.010000000000000009")
        );
        assert_eq!(to_fixed(0.125, 2), "0.13");
        assert_eq!(to_fixed(0.995, 2), "0.99");
        assert_eq!(to_fixed(0.999, 2), "1.00");
        assert_eq!(to_fixed(0.0, 2), "0.00");
    }
}
