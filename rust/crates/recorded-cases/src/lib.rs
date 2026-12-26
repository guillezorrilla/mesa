//! A ported crate's recorded cases, `cases.jsonl` beside its Cargo.toml: one call of its
//! TypeScript original per line, `{"fn", "args", "ok"}` or `{"fn", "args", "error", "error_type"}`,
//! with the JS values JSON cannot hold as one-key markers (`{"$num": "NaN"}`, `{"$undefined": true}`,
//! ...). [`run`] calls the port on each, its arguments as the JS bridge handed them to Rust, and
//! holds it to the recording as rust-anything's `diff` did: a result equal as `JSON.stringify`
//! prints it, a thrown error of the recorded class (a built-in class by the `TypeError: ` prefix the
//! port's error starts with, an original's own class as a plain error).

#![forbid(unsafe_code)]

use serde_json::Value;

/// JS's built-in error classes a port names by prefixing its error; any other error is a plain `Error`.
const BUILT_IN: [&str; 7] = [
    "TypeError",
    "RangeError",
    "SyntaxError",
    "ReferenceError",
    "URIError",
    "EvalError",
    "AggregateError",
];

/// Runs every case in `file` through `call` (the port's function by its JS name, the recorded
/// arguments) and panics naming the first few that disagree.
pub fn run(file: &str, call: impl Fn(&str, &[Value]) -> Result<Value, String>) {
    let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let mut failed = Vec::new();
    let mut total = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        total += 1;
        let case: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{file}: {e}"));
        let name = case["fn"].as_str().expect("fn");
        let args = case["args"].as_array().map_or(&[][..], Vec::as_slice);
        let got = call(name, args);
        let agrees = match (&got, case.get("ok")) {
            (Ok(value), Some(want)) => same(value, want),
            (Err(message), None) => class(message) == expected_class(&case),
            _ => false,
        };
        if !agrees {
            failed.push(format!(
                "{line}
  got {got:?}"
            ));
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {total} recorded cases disagree:\n{}",
        failed.len(),
        failed
            .iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Equal as `JSON.stringify` prints them: numbers by value, an object's keys in JS's order.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            let (kx, ky) = (js_order(x), js_order(y));
            kx == ky && kx.iter().all(|k| same(&x[*k], &y[*k]))
        }
        _ => a == b,
    }
}

/// An object's keys as JS orders them: array indices ascending, then the rest as inserted.
fn js_order(map: &serde_json::Map<String, Value>) -> Vec<&String> {
    let index = |k: &str| {
        k.parse::<u32>()
            .ok()
            .filter(|n| *n < u32::MAX && n.to_string() == k)
    };
    let mut keys: Vec<&String> = map.keys().filter(|k| index(k).is_some()).collect();
    keys.sort_by_key(|k| index(k));
    keys.extend(map.keys().filter(|k| index(k).is_none()));
    keys
}

/// The class a port's error reaches JS as.
fn class(message: &str) -> &str {
    BUILT_IN
        .iter()
        .find(|c| {
            message
                .strip_prefix(**c)
                .is_some_and(|rest| rest.starts_with(": "))
        })
        .copied()
        .unwrap_or("Error")
}

/// The class the port must raise for the recorded one: itself when built in, else a plain `Error`.
fn expected_class(case: &Value) -> &str {
    match case["error_type"].as_str() {
        Some(c) if BUILT_IN.contains(&c) => c,
        _ => "Error",
    }
}

/// A structured argument as the bridge passed it: its recorded JSON text, markers kept; an absent
/// one is `undefined`.
pub fn json(args: &[Value], i: usize) -> String {
    args.get(i)
        .map_or_else(|| r#"{"$undefined":true}"#.to_owned(), Value::to_string)
}

/// A JS value absent, `undefined` or `null`, which an optional parameter takes as none.
fn nullish(v: Option<&Value>) -> bool {
    v.is_none_or(|v| v.is_null() || v.get("$undefined").is_some())
}

/// A string argument; anything else is the TypeError the bridge throws.
pub fn string(args: &[Value], i: usize) -> Result<String, String> {
    match args.get(i) {
        Some(Value::String(s)) => Ok(s.clone()),
        other => Err(format!(
            "TypeError: argument {} is not a string: {other:?}",
            i + 1
        )),
    }
}

/// An optional string argument.
pub fn opt_string(args: &[Value], i: usize) -> Result<Option<String>, String> {
    if nullish(args.get(i)) {
        return Ok(None);
    }
    string(args, i).map(Some)
}

/// A number argument, `{"$num": ...}` for NaN, the infinities and -0.
pub fn number(args: &[Value], i: usize) -> Result<f64, String> {
    let v = args.get(i);
    v.and_then(Value::as_f64)
        .or_else(|| v.and_then(|v| v["$num"].as_str()).and_then(num))
        .ok_or_else(|| format!("TypeError: argument {} is not a number: {v:?}", i + 1))
}

fn num(text: &str) -> Option<f64> {
    match text {
        "NaN" => Some(f64::NAN),
        "Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        "-0" => Some(-0.0),
        other => other.parse().ok(),
    }
}

/// An optional number argument.
pub fn opt_number(args: &[Value], i: usize) -> Result<Option<f64>, String> {
    if nullish(args.get(i)) {
        return Ok(None);
    }
    number(args, i).map(Some)
}

/// An array of strings.
pub fn strings(args: &[Value], i: usize) -> Result<Vec<String>, String> {
    args.get(i)
        .and_then(Value::as_array)
        .and_then(|a| a.iter().map(|s| s.as_str().map(str::to_owned)).collect())
        .ok_or_else(|| format!("TypeError: argument {} is not an array of strings", i + 1))
}

/// Reads a structured argument sent by the JS bridge.
pub fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    if text == "{\"$undefined\":true}" {
        if let Ok(value) = serde_json::from_str::<T>(text) {
            return Ok(value);
        }
        return serde_json::from_str::<T>("null").map_err(|e| format!("TypeError: {e}"));
    }
    let mut de = serde_json::Deserializer::from_str(text);
    de.disable_recursion_limit();
    let value =
        <T as serde::Deserialize>::deserialize(&mut de).map_err(|e| format!("TypeError: {e}"))?;
    de.end().map_err(|e| format!("TypeError: {e}"))?;
    Ok(value)
}

/// Writes a structured result for the JS bridge.
pub fn to_json<T: serde::Serialize>(value: &T) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

/// A result the bridge returned as JSON text, its markers kept.
pub fn decode(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compares_as_json_stringify_prints() {
        let a: Value = serde_json::from_str(r#"{"b":1,"5":0,"01":2,"1":3}"#).unwrap();
        let b: Value = serde_json::from_str(r#"{"1":3,"5":0,"b":1.0,"01":2}"#).unwrap();
        assert!(same(&a, &b));
        let c: Value = serde_json::from_str(r#"{"01":2,"b":1,"5":0,"1":3}"#).unwrap();
        assert!(!same(&a, &c));
        assert!(!same(&json!([1, 2]), &json!([1])));
        assert!(!same(&json!("1"), &json!(1)));
    }

    #[test]
    fn reads_an_error_class_from_its_prefix() {
        assert_eq!(class("RangeError: digits"), "RangeError");
        assert_eq!(class("RangeError digits"), "Error");
        assert_eq!(class("a: not valid YAML"), "Error");
        assert_eq!(expected_class(&json!({"error_type": "MesaError"})), "Error");
        assert_eq!(
            expected_class(&json!({"error_type": "TypeError"})),
            "TypeError"
        );
    }
}
