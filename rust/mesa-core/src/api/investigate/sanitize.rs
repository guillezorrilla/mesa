//! What an agent may see of an exchange: names, types, statuses and codes, never a value.
use serde_json::{Map, Value, json};

use super::{Request, Response, secret_in};
use crate::api::model::token;
use crate::api::snippet::header_value;
use crate::api::store::{credential_header, sensitive};

/// Fields of an error that name the input at fault or the rule it broke.
const FAULT: [&str; 13] = [
    "loc",
    "field",
    "param",
    "parameter",
    "path",
    "pointer",
    "property",
    "instancepath",
    "type",
    "code",
    "rule",
    "keyword",
    "constraint",
];

/// Whether `text` reads as an identifier rather than a value: no address, id or random token.
fn identifier(text: &str) -> bool {
    let bytes = text.as_bytes();
    let count = |test: fn(&u8) -> bool| bytes.iter().filter(|b| test(b)).count();
    let humps = bytes
        .windows(2)
        .filter(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase())
        .count();
    bytes.len() <= 40
        && bytes
            .first()
            .is_some_and(|b| b.is_ascii_alphabetic() || b"_$".contains(b))
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || b"_-$".contains(b))
        && count(u8::is_ascii_digit) <= 3
        && humps <= 4
        && text.split(['_', '-']).all(|part| part.len() <= 24)
        && secret_in(bytes).is_none()
}

fn version(text: &str) -> bool {
    text.strip_prefix('v')
        .is_some_and(|n| (1..=2).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

/// A route parameter as its framework writes it, or an API Studio variable.
pub(super) fn parameter(text: &str) -> bool {
    text.strip_prefix(':')
        .or_else(|| text.strip_prefix("{{")?.strip_suffix("}}"))
        .or_else(|| text.strip_prefix('{')?.strip_suffix('}'))
        .is_some_and(|name| identifier(name.trim()))
}

fn route(path: &str) -> String {
    // The segment after a plural names one record, and one after a sensitive word may be a secret.
    let mut value_next = false;
    path.split('/')
        .filter(|part| !part.is_empty())
        .take(16)
        .map(|part| {
            let known = version(part)
                || parameter(part)
                || (!value_next && identifier(part) && !part.bytes().any(|b| b.is_ascii_digit()));
            value_next = known && !parameter(part) && (part.ends_with('s') || sensitive(part));
            if known {
                format!("/{part}")
            } else {
                "/:segment".into()
            }
        })
        .collect()
}

pub(super) fn parts(raw: &str) -> (&str, &str, &str) {
    let raw = raw.split('#').next().unwrap_or_default();
    let (base, query) = raw.split_once('?').unwrap_or((raw, ""));
    let (host, path) = match base.find("}}") {
        Some(end) if base.starts_with("{{") && parameter(&base[..end + 2]) => {
            (&base[..end + 2], &base[end + 2..])
        }
        _ => {
            let rest = base.split_once("://").map_or(base, |(_, rest)| rest);
            ("[host]", rest.find('/').map_or("", |at| &rest[at..]))
        }
    };
    (host, path, query)
}

fn address(raw: &str) -> String {
    let (host, path, query) = parts(raw);
    let mut out = format!("{host}{}", route(path));
    for (i, (key, _)) in url::form_urlencoded::parse(query.as_bytes())
        .take(40)
        .enumerate()
    {
        out.push(if i == 0 { '?' } else { '&' });
        out.push_str(if identifier(&key) { &key } else { "[name]" });
        out.push_str("={{value}}");
    }
    out
}

struct Shape<'a> {
    /// Values still described, so a large body stays a short message.
    left: usize,
    refused: bool,
    failed_fields: &'a [&'a str],
    partial: bool,
}

impl Shape<'_> {
    fn fault(text: &str) -> bool {
        text.len() <= 128
            && text
                .split(['/', '.', '[', ']'])
                .filter(|part| !part.is_empty())
                .all(|part| {
                    identifier(part)
                        || (part.len() <= 3 && part.bytes().all(|b| b.is_ascii_digit()))
                })
    }

    fn relevant(&self, name: &str) -> bool {
        self.failed_fields.contains(&name)
            || (self.refused
                && (FAULT.contains(&name)
                    || matches!(
                        name,
                        "error" | "errors" | "detail" | "details" | "violations"
                    )))
    }

    fn of(&mut self, value: &Value, key: &str, depth: usize) -> Value {
        if self.left == 0 || depth > 8 {
            self.partial = true;
            return json!("...");
        }
        self.left -= 1;
        if sensitive(key) {
            return json!("[redacted]");
        }
        let fault = self.refused && FAULT.contains(&key.to_ascii_lowercase().as_str());
        match value {
            Value::Null => Value::Null,
            Value::Bool(_) => json!("<boolean>"),
            Value::Number(n) if n.is_f64() => json!("<number>"),
            Value::Number(_) => json!("<integer>"),
            Value::String(text) if text.is_empty() => json!("<empty string>"),
            // A plain `path` is often the request's own, with its values in it.
            Value::String(text)
                if fault && !key.eq_ignore_ascii_case("path") && Self::fault(text) =>
            {
                json!(text)
            }
            Value::String(_) => json!("<string>"),
            Value::Array(items) if fault => {
                self.partial |= items.len() > 12;
                items
                    .iter()
                    .take(12)
                    .map(|item| match item {
                        Value::String(text) if Self::fault(text) => json!(text),
                        Value::Number(n) if n.as_u64().is_some_and(|n| n < 1000) => item.clone(),
                        _ => self.of(item, "", depth + 1),
                    })
                    .collect()
            }
            Value::Array(items) => {
                let mut kinds: Vec<Value> = Vec::new();
                self.partial |= items.len() > 1;
                for item in items.iter().take(8) {
                    if self.left == 0 || kinds.len() == 3 {
                        self.partial = true;
                        break;
                    }
                    let kind = self.of(item, "", depth + 1);
                    if self.left == 0 && !kinds.is_empty() {
                        break;
                    }
                    if !kinds.contains(&kind) {
                        kinds.push(kind);
                    }
                }
                Value::Array(kinds)
            }
            Value::Object(fields) => {
                let mut shape = Map::new();
                // A large data field must not crowd out an error or a failed check.
                let mut ordered = Vec::new();
                for priority in [true, false] {
                    ordered.extend(
                        fields
                            .iter()
                            .filter(|(name, _)| self.relevant(name) == priority)
                            .take(24 - ordered.len()),
                    );
                }
                self.partial |= ordered.len() < fields.len();
                for (name, value) in ordered {
                    if self.left == 0 {
                        self.partial = true;
                        break;
                    }
                    let kind = self.of(value, name, depth + 1);
                    let name = if identifier(name) { name } else { "[name]" };
                    shape.insert(name.to_owned(), kind);
                }
                Value::Object(shape)
            }
        }
    }
}

fn body(text: &str, refused: bool, failed_fields: &[&str]) -> String {
    if text.is_empty() {
        return "Body: empty".into();
    }
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return format!("Body: not JSON, {} bytes", text.len());
    };
    let mut shape = Shape {
        left: 96,
        refused,
        failed_fields,
        partial: false,
    };
    let shown = shape.of(&value, "", 0);
    let sample = if shape.partial { " (sample)" } else { "" };
    format!("Body shape{sample}: {shown}")
}

fn method(text: &str) -> &str {
    if identifier(text) && token(text) {
        text
    } else {
        "[method]"
    }
}

pub(super) fn sent(sent: &super::Sent) -> String {
    let verb = method(&sent.method);
    let path = sent.route.as_deref().map(route).unwrap_or_default();
    let bytes = sent
        .input_bytes
        .map_or(String::new(), |n| format!(" ({n} bytes)"));
    format!("{verb} [host]{path}{bytes}\nOriginal exchange. The edited draft is excluded.")
}

pub fn request(request: &Request) -> String {
    let mut lines = vec![format!(
        "{} {}",
        method(&request.method),
        address(&request.url)
    )];
    for row in request
        .headers
        .iter()
        .filter(|row| {
            row.enabled && !row.key.is_empty() && !credential_header(&row.key, &row.description)
        })
        .take(40)
    {
        lines.push(if identifier(&row.key) {
            format!("{}: {}", row.key, header_value(row))
        } else {
            "[name]: {{value}}".into()
        });
    }
    if request
        .body_draft
        .as_ref()
        .is_some_and(|draft| draft.is_upload())
    {
        lines.push("Body: file or multipart form (contents omitted)".into());
    } else {
        lines.push(body(&request.body, false, &[]));
    }
    lines.join("\n")
}

fn check(label: &str) -> &str {
    let number =
        |text: &str| (1..=10).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    if label.split_once(" is ").is_some_and(|(path, kind)| {
        path.strip_prefix('/').is_some_and(Shape::fault)
            && matches!(
                kind,
                "array" | "object" | "string" | "number" | "boolean" | "null"
            )
    }) || label.strip_prefix("Status equals ").is_some_and(number)
        || label
            .strip_prefix("Response within ")
            .and_then(|rest| rest.strip_suffix(" ms"))
            .is_some_and(number)
        || label
            .strip_prefix("JSON contains /")
            .is_some_and(Shape::fault)
    {
        label
    } else {
        "[test]"
    }
}

pub fn response(response: &Response) -> String {
    let mut lines = vec![format!(
        "HTTP {} in {} ms, {} bytes",
        response.status, response.elapsed_ms, response.bytes
    )];
    if let Some(row) = response
        .headers
        .iter()
        .find(|row| row.key.eq_ignore_ascii_case("content-type"))
    {
        // Its parameters, such as the charset, are no part of the type.
        let mut plain = row.clone();
        plain.value = row.value.split(';').next().unwrap_or_default().to_owned();
        lines.push(format!("Content-Type: {}", header_value(&plain)));
    }
    let mut failed_fields = Vec::new();
    let passed = response.outcomes.iter().filter(|o| o.passed).count();
    for outcome in response.outcomes.iter().filter(|o| !o.passed).take(32) {
        let label = check(&outcome.label);
        if let Some(pointer) = label.strip_prefix("JSON contains /") {
            failed_fields.extend(pointer.split('/').take(8));
        }
        lines.push(format!("Test failed: {label}"));
    }
    if passed > 4 {
        lines.push(format!("Tests passed: {passed}"));
    } else {
        for outcome in response.outcomes.iter().filter(|o| o.passed) {
            lines.push(format!("Test passed: {}", check(&outcome.label)));
        }
    }
    lines.push(body(&response.body, response.status >= 400, &failed_fields));
    lines.join("\n")
}

/// Only what Mesa itself says of a failed send; anything else may quote the address.
pub fn error(text: &str) -> String {
    let known = [
        "Request timed out.",
        "Could not start curl.",
        "Redirect limit reached.",
    ]
    .into_iter()
    .find(|known| *known == text)
    .unwrap_or("The request failed before a response arrived.");
    format!("No response. {known}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_keeps_its_words_and_drops_records_and_secrets() {
        for (raw, shown) in [
            (
                "https://a:b@x.test/api/v2/orders/ada/items?limit=5&ada@x.test=1#k",
                "[host]/api/v2/orders/:segment/items?limit={{value}}&[name]={{value}}",
            ),
            (
                "{{base}}/users/{{userId}}/profile",
                "{{base}}/users/{{userId}}/profile",
            ),
            (
                "{{base}}/reset-token/hunter",
                "{{base}}/reset-token/:segment",
            ),
            ("https://x.test/f/81f0c2d9a7b3", "[host]/f/:segment"),
        ] {
            assert_eq!(address(raw), shown);
        }
    }

    #[test]
    fn a_refusal_names_the_field_and_rule_without_the_value() {
        let text = body(
            r#"{"detail":[{"loc":["body","quantity"],"msg":"got ada@x.test","type":"int_type","input":"ada"}],"path":"/users/ada"}"#,
            true,
            &[],
        );
        assert!(
            text.contains("\"quantity\"") && text.contains("\"int_type\""),
            "{text}"
        );
        assert!(!text.contains("ada"), "{text}");
        assert!(!body(r#"{"type":"ada"}"#, false, &[]).contains("ada"));
    }
}
