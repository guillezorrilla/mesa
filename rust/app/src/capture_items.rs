//! vault/capture/items.ts `captureItems`: the decisions and notes a vault-capture run returned, a
//! JSON array (a code fence around it allowed), read as CaptureSchema reads it, at most 3, with
//! zod's message for the first item that does not read.

use serde_json::{Map, Value};

/// CAPTURE_MAX_ITEMS.
const MAX_ITEMS: usize = 3;

/// One item a capture saves, its texts trimmed.
pub struct Item {
    pub decision: bool,
    pub title: String,
    /// A decision's decision and rationale; a note's body as `text`.
    pub text: String,
    pub rationale: String,
    pub probabilities: Option<Map<String, Value>>,
    pub confidence: Option<Value>,
    pub updates: Option<String>,
}

/// zod's name of a value's type in its messages.
fn type_of(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn expected(what: &str, v: Option<&Value>) -> String {
    let got = v.map_or("undefined", type_of);
    format!("Invalid input: expected {what}, received {got}")
}

/// The output's JSON: trimmed, a ``````json` fence taken off, trimmed again.
fn unfenced(output: &str) -> &str {
    let text = crate::schema::js_trim(output);
    let inner = text
        .strip_prefix("```")
        .and_then(|t| t.strip_suffix("\n```"))
        .and_then(|body| {
            // `(?:json)?\s*\n`: the leading blanks up to their last newline, `json` first if it fits.
            let after = |rest: &'_ str| {
                let blanks = rest.len() - rest.trim_start_matches(char::is_whitespace).len();
                rest[..blanks].rfind('\n').map(|at| at + 1)
            };
            let json = body
                .strip_prefix("json")
                .and_then(|rest| Some(&rest[after(rest)?..]));
            json.or_else(|| Some(&body[after(body)?..]))
        });
    crate::schema::js_trim(inner.unwrap_or(text))
}

/// `text` (`z.string().trim().min(1)`) at `field`: the trimmed text, or zod's message.
fn text(item: &Map<String, Value>, field: &str) -> Result<String, String> {
    match item.get(field) {
        Some(Value::String(s)) => {
            let t = crate::schema::js_trim(s);
            if t.is_empty() {
                return Err("Too small: expected string to have >=1 characters".into());
            }
            Ok(t.to_string())
        }
        other => Err(expected("string", other)),
    }
}

/// `unit`: a number from 0 to 1.
fn unit(v: &Value) -> Result<Value, String> {
    let n = v.as_f64().ok_or_else(|| expected("number", Some(v)))?;
    if n < 0.0 {
        return Err("Too small: expected number to be >=0".into());
    }
    if n > 1.0 {
        return Err("Too big: expected number to be <=1".into());
    }
    Ok(crate::js_json::number(n))
}

/// One item, or its issue's path below the item and message.
fn item(raw: &Value) -> Result<Item, (String, String)> {
    fn at(field: &'static str) -> impl Fn(String) -> (String, String) {
        move |m| (format!(".{field}"), m)
    }
    let Value::Object(o) = raw else {
        return Err((String::new(), expected("object", Some(raw))));
    };
    let decision = match o.get("kind").and_then(Value::as_str) {
        Some("decision") => true,
        Some("note") => false,
        _ => {
            let message = "Invalid discriminator value. Expected 'decision' | 'note'";
            return Err((".kind".into(), message.into()));
        }
    };
    let title = text(o, "title").map_err(at("title"))?;
    let (text_field, rationale) = if decision {
        let d = text(o, "decision").map_err(at("decision"))?;
        (d, text(o, "rationale").map_err(at("rationale"))?)
    } else {
        (text(o, "body").map_err(at("body"))?, String::new())
    };
    let mut probabilities = None;
    let mut confidence = None;
    if decision {
        match o.get("probabilities") {
            None | Some(Value::Null) => {}
            Some(Value::Object(p)) => {
                let mut out = Map::new();
                for (k, v) in p {
                    if k.is_empty() {
                        return Err((
                            format!(".probabilities.{k}"),
                            "Invalid key in record".into(),
                        ));
                    }
                    let n = unit(v).map_err(|m| (format!(".probabilities.{k}"), m))?;
                    out.insert(k.clone(), n);
                }
                probabilities = Some(out);
            }
            Some(other) => return Err((".probabilities".into(), expected("record", Some(other)))),
        }
        confidence = match o.get("confidence") {
            None | Some(Value::Null) => None,
            Some(v) => Some(unit(v).map_err(at("confidence"))?),
        };
    }
    let updates = match o.get("updates") {
        None | Some(Value::Null) => None,
        Some(_) => Some(text(o, "updates").map_err(at("updates"))?),
    };
    Ok(Item {
        decision,
        title,
        text: text_field,
        rationale,
        probabilities,
        confidence,
        updates,
    })
}

/// `captureItems`: the items, or the message of the `internal` error a capture fails with.
pub fn items(output: &str) -> Result<Vec<Item>, String> {
    let raw: Value = serde_json::from_str(unfenced(output))
        .map_err(|_| "the vault-capture run returned no JSON array".to_string())?;
    let fail = |path: String, message: String| {
        let at = if path.is_empty() {
            String::new()
        } else {
            format!(" at {path}")
        };
        format!("the vault-capture run returned items that do not read{at}: {message}")
    };
    let Value::Array(list) = &raw else {
        return Err(fail(String::new(), expected("array", Some(&raw))));
    };
    let mut items = Vec::new();
    for (i, raw) in list.iter().enumerate() {
        items.push(item(raw).map_err(|(path, m)| fail(format!("{i}{path}"), m))?);
    }
    items.truncate(MAX_ITEMS);
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_items_as_capture_items_does() {
        assert_eq!(unfenced("```json\n[]\n```"), "[]");
        assert_eq!(unfenced(" ```\n [1]\n``` "), "[1]");
        assert_eq!(unfenced("```\n```"), "```\n```");
        let e = |s: &str| items(s).err().unwrap();
        assert_eq!(
            e("[{}]"),
            "the vault-capture run returned items that do not read at 0.kind: Invalid discriminator value. Expected 'decision' | 'note'"
        );
        assert_eq!(
            e("{}"),
            "the vault-capture run returned items that do not read: Invalid input: expected array, received object"
        );
        assert_eq!(
            e(
                r#"[{"kind":"decision","title":"t","decision":"d","rationale":"r","probabilities":{"":0.5}}]"#
            ),
            "the vault-capture run returned items that do not read at 0.probabilities.: Invalid key in record"
        );
        assert_eq!(
            items(r#"[{"kind":"note","title":" t ","body":"b","updates":null}]"#).unwrap()[0].title,
            "t"
        );
    }
}
