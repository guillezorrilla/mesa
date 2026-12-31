//! What an agent may see of an exchange: names, types, statuses and codes, never a value.
mod shape;
use shape::body;

use super::{Request, Response, secret_in};
use crate::api::model::token;
use crate::api::snippet::header_value;
use crate::api::store::{credential_header, sensitive};

/// Whether `text` reads as an identifier rather than a value: no address, id or random token.
pub(in crate::api) fn identifier(text: &str) -> bool {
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
pub(in crate::api) fn parameter(text: &str) -> bool {
    text.strip_prefix(':')
        .or_else(|| text.strip_prefix("{{")?.strip_suffix("}}"))
        .or_else(|| text.strip_prefix('{')?.strip_suffix('}'))
        .map(str::trim)
        // A greedy one takes several segments.
        .is_some_and(|name| identifier(name.strip_suffix('+').unwrap_or(name)))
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

pub(in crate::api) fn parts(raw: &str) -> (&str, &str, &str) {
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

fn fault(text: &str) -> bool {
    text.len() <= 128
        && text
            .split(['/', '.', '[', ']'])
            .filter(|part| !part.is_empty())
            .all(|part| {
                identifier(part) || (part.len() <= 3 && part.bytes().all(|b| b.is_ascii_digit()))
            })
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

pub fn request(request: &Request, response: Option<&Response>) -> String {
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
        // Give the rejected input priority over unrelated fields in a wide request.
        let refusal = response
            .filter(|r| matches!(r.status, 400 | 422))
            .and_then(|r| serde_json::from_str::<serde_json::Value>(&r.body).ok());
        let mut fields = Vec::new();
        if let Some(value) = &refusal {
            shape::rejected_fields(value, &mut fields);
        }
        lines.push(body(&request.body, false, &fields));
    }
    lines.join("\n")
}

fn json_type(text: &str) -> bool {
    matches!(
        text,
        "array" | "object" | "string" | "number" | "boolean" | "null"
    )
}

fn check(label: &str) -> &str {
    let number =
        |text: &str| (1..=10).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    let field = |path: &str| path == "Body" || path.strip_prefix('/').is_some_and(fault);
    let header = |text: &str| {
        text.strip_prefix("Header ")
            .is_some_and(|name| identifier(name) && !sensitive(name))
    };
    // Equality labels include the expected value. Only identify the assertion's target.
    if let Some((target, _)) = label.split_once(" equals ")
        && (field(target) || header(target))
    {
        return target;
    }
    if label
        .split_once(" is ")
        .is_some_and(|(path, kind)| field(path) && json_type(kind))
        || label.strip_suffix(" is present").is_some_and(header)
        || label.strip_prefix("Status equals ").is_some_and(number)
        || label
            .strip_prefix("Response within ")
            .and_then(|rest| rest.strip_suffix(" ms"))
            .is_some_and(number)
        || label.strip_prefix("JSON contains /").is_some_and(fault)
    {
        label
    } else {
        "[test]"
    }
}

pub fn response(response: &Response, error: Option<&str>) -> String {
    let partial = response.exchange.as_ref().filter(|e| e.incomplete);
    let mut lines = vec![format!(
        "{}HTTP {} in {} ms, {} bytes",
        if partial.is_some() { "Partial " } else { "" },
        response.status,
        response.elapsed_ms,
        response.bytes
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
    if let Some(exchange) = partial {
        // An interrupted payload is not a complete document. Keep only transfer metadata.
        let reason = error
            .and_then(known_reason)
            .unwrap_or("Response interrupted.");
        lines.push(format!(
            "{reason} Timeout limit {} ms. Checks did not run.",
            exchange.settings.timeout_ms,
        ));
        return lines.join("\n");
    }
    let mut failed_fields = Vec::new();
    let passed = response.outcomes.iter().filter(|o| o.passed).count();
    for outcome in response.outcomes.iter().filter(|o| !o.passed).take(32) {
        let label = check(&outcome.label);
        let target = label.strip_prefix("JSON contains ").unwrap_or(label);
        let path = target.split_once(" is ").map_or(target, |(path, _)| path);
        if let Some(pointer) = path.strip_prefix('/') {
            failed_fields.extend(pointer.split('/').take(8));
        }
        // Type checks may target an array element outside the sample. Never copy the value.
        let actual = outcome
            .actual
            .split_once(": ")
            .map_or(outcome.actual.as_str(), |(kind, _)| kind);
        if label
            .split_once(" is ")
            .is_some_and(|(_, kind)| json_type(kind))
            && json_type(actual)
        {
            lines.push(format!("Test failed: {label}, received {actual}"));
        } else {
            lines.push(format!("Test failed: {label}"));
        }
    }
    let failed = response.outcomes.len() - passed;
    if failed > 32 {
        lines.push(format!("Showing 32 of {failed} failed tests."));
    }
    if passed > 4 {
        lines.push(format!("Tests passed: {passed}"));
    } else {
        for outcome in response.outcomes.iter().filter(|o| o.passed) {
            lines.push(format!("Test passed: {}", check(&outcome.label)));
        }
    }
    if let Some(hint) = crate::api::guidance::hint(response.status, &response.body) {
        lines.push(format!("Local diagnostic: {hint}"));
    }
    lines.push(body(&response.body, response.status >= 400, &failed_fields));
    lines.join("\n")
}

/// Only what Mesa itself says of a failed send; anything else may quote the address.
fn known_reason(text: &str) -> Option<&'static str> {
    use crate::api::transport::{CANCELLED, DROPPED, OFFLINE, TIMEOUT, TLS};
    // A write adds a warning after the reason.
    [
        TIMEOUT,
        CANCELLED,
        DROPPED,
        OFFLINE,
        TLS,
        "Could not start curl.",
        "Redirect limit reached.",
    ]
    .into_iter()
    .find(|known| text.starts_with(known))
}

pub fn error(text: &str) -> String {
    let known = known_reason(text).unwrap_or("The request failed before a response arrived.");
    format!("No response. {known}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_write_keeps_its_known_reason_only() {
        let failed = error("Request timed out. Write outcome unknown at https://x.test");
        assert_eq!(failed, "No response. Request timed out.");
        assert!(!error("curl: https://x.test refused").contains("x.test"));
    }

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

    #[test]
    fn diagnostics_never_promote_reflected_input_to_fault_metadata() {
        let text = body(
            r#"{
            "data":{"error":{"code":"private-code"},"type":"private-type"},
            "detail":[{"input":{"code":"private-value","loc":["private-name"]},
                       "type":"invalid","loc":["body","quantity"],
                       "context":{"field":"private-field","details":{"rule":"private-rule"}}}],
            "errors":[{"field":"amount","code":"too_small","received":{"type":"private-copy"}}]
        }"#,
            true,
            &[],
        );
        assert!(!text.contains("private"), "{text}");
        for expected in ["invalid", "quantity", "amount", "too_small"] {
            assert!(text.contains(expected), "{text}");
        }
    }
}
