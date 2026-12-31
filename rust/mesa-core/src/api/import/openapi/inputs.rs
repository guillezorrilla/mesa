//! Only declarative inputs. Never follow references or copy credential examples.
use super::{Request, Value, text, warn};
use crate::api::import::contains_credentials;
use crate::api::{Auth, Check, Pair, model::token, sensitive, store::API_KEY_NOTE};
use serde_json::json;
use std::collections::HashSet;

pub(in crate::api::import) fn header(key: &str, value: &str) -> Pair {
    Pair {
        key: key.into(),
        value: value.into(),
        enabled: true,
        description: String::new(),
    }
}

pub(super) fn prepare(
    request: &mut Request,
    security: Security<'_>,
    item: &Value,
    op: &Value,
    warnings: &mut Vec<String>,
) {
    let mut hints = Vec::new();
    let mut parameters = HashSet::new();
    for node in [op, item] {
        for param in node["parameters"].as_array().into_iter().flatten() {
            let place = text(&param["in"]);
            let mut name = text(&param["name"]);
            if place == "path" {
                name = name.strip_suffix('+').unwrap_or(name);
            }
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            {
                warn(warnings, "Skipped unsupported or referenced parameters.");
                continue;
            }
            let mut input = format!("{{{{{name}}}}}");
            if !parameters.insert((place, name)) {
                continue;
            }
            match place {
                "path" => {
                    let greedy = format!("{{{{{name}+}}}}");
                    if request.url.contains(&greedy) {
                        input = greedy;
                    }
                }
                "query" if param["required"] == true => {
                    request
                        .url
                        .push(if request.url.contains('?') { '&' } else { '?' });
                    request.url.push_str(&format!("{name}={input}"));
                }
                "header" if param["required"] == true && !sensitive(name) => {
                    request.headers.push(header(name, &input))
                }
                _ => {
                    warn(warnings, "Skipped optional or unsupported parameters.");
                    continue;
                }
            }
            let kind = param["schema"]["type"].as_str().unwrap_or("unknown type");
            hints.push(format!("{input} ({kind})"));
        }
    }
    let mut notes = vec![];
    if !hints.is_empty() {
        notes.push(format!("Supply {} before sending.", hints.join(", ")));
    }
    if op.get("requestBody").is_some() {
        notes.extend(body(request, op, warnings).map(str::to_owned));
    }
    notes.extend(security.apply(request, warnings).map(str::to_owned));
    if !request.body.is_empty() {
        request
            .headers
            .push(header("Content-Type", "application/json"));
    }
    if let Some(responses) = op["responses"].as_object() {
        let mut success = responses
            .keys()
            .filter_map(|s| s.parse::<u16>().ok())
            .filter(|n| (200..300).contains(n));
        if let (Some(status), None) = (success.next(), success.next()) {
            request.checks.push(Check::Status(status));
        }
    }
    if request.checks.is_empty() {
        notes.push("No single success status is declared, so there is no test.".into());
    }
    request.description = notes.join(" ");
}

// Borrow shared scheme data until the expansion budget has accepted this operation.
pub(super) enum Security<'a> {
    None,
    Bearer,
    ApiKey(&'a str),
    Basic,
    Unsupported,
}

impl<'a> Security<'a> {
    pub(super) fn resolve(doc: &'a Value, op: &Value) -> Self {
        let Some(requirements) = op
            .get("security")
            .unwrap_or(&doc["security"])
            .as_array()
            .filter(|s| !s.is_empty())
        else {
            return Self::None;
        };
        let scheme = requirements[0]
            .as_object()
            .filter(|o| o.len() == 1 && requirements.len() == 1)
            .and_then(|o| o.keys().next())
            .map(|name| &doc["components"]["securitySchemes"][name]);
        match scheme {
            Some(s) if s["type"] == "http" && text(&s["scheme"]).eq_ignore_ascii_case("bearer") => {
                Self::Bearer
            }
            Some(s) if s["type"] == "http" && text(&s["scheme"]).eq_ignore_ascii_case("basic") => {
                Self::Basic
            }
            Some(s) if s["type"] == "apiKey" && s["in"] == "header" => {
                Self::ApiKey(text(&s["name"]))
            }
            _ => Self::Unsupported,
        }
    }

    pub(super) fn header_bytes(&self) -> usize {
        // Reserve the decimal suffix too, before scanning for name collisions.
        const MAX_SUFFIX: usize = u32::MAX.ilog10() as usize + 1;
        match self {
            Self::ApiKey(name) => name.len() + API_KEY_NOTE.len() + "{{apiKey}}".len() + MAX_SUFFIX,
            Self::Bearer => "Authorization".len() + "Bearer {{token}}".len() + MAX_SUFFIX,
            _ => 0,
        }
    }

    /// What the reader still has to supply.
    fn apply(self, request: &mut Request, warnings: &mut Vec<String>) -> Option<&'static str> {
        let row = match self {
            Self::None => return None,
            Self::Basic => {
                request.auth = Some(Auth::Curl(crate::api::Scheme::Basic));
                return Some("Mesa asks for the user name and password when sending.");
            }
            Self::Bearer => {
                let input = credential_input(request, "token");
                header("Authorization", &format!("Bearer {input}"))
            }
            Self::ApiKey(name) if token(name) => {
                let mut row = header(name, &credential_input(request, "apiKey"));
                row.description = API_KEY_NOTE.into();
                row
            }
            _ => {
                request.auth = Some(Auth::Blocked);
                warn(
                    warnings,
                    "Choose authorization for unsupported security requirements before sending.",
                );
                return Some("Choose authorization before sending.");
            }
        };
        request.headers.push(row);
        Some("The credential is a placeholder.")
    }
}

// Transport expands one value per name, even across the URL, body and headers.
fn credential_input(request: &Request, base: &str) -> String {
    let used: HashSet<_> = [request.url.as_str(), request.body.as_str()]
        .into_iter()
        .chain(request.headers.iter().map(|h| h.value.as_str()))
        .flat_map(|field| field.split("{{").skip(1))
        .filter_map(|part| part.split_once("}}").map(|(name, _)| name.trim()))
        .collect();
    let mut name = base.to_owned();
    let mut suffix = 2_u32;
    while used.contains(name.as_str()) {
        name = format!("{base}{suffix}");
        suffix += 1;
    }
    format!("{{{{{name}}}}}")
}

fn has_password(schema: &Value) -> bool {
    match schema {
        Value::Object(fields) => {
            text(&schema["format"]).eq_ignore_ascii_case("password")
                || fields.values().any(has_password)
        }
        Value::Array(items) => items.iter().any(has_password),
        _ => false,
    }
}

/// One invented value of this shape. None when the schema does not say enough.
fn sample(schema: &Value, depth: usize) -> Option<Value> {
    if depth > 12 {
        return None;
    }
    if let Some(first) = schema["enum"].get(0).filter(|v| !contains_credentials(v)) {
        return Some(first.clone());
    }
    let parts = schema["allOf"].as_array();
    let fields = schema["properties"].as_object();
    if parts.is_some() || fields.is_some() {
        let mut whole = serde_json::Map::new();
        // A part that says too little, such as an unread reference, leaves the others.
        for part in parts.into_iter().flatten() {
            if let Some(Value::Object(part)) = sample(part, depth + 1) {
                whole.extend(part);
            }
        }
        for (key, field) in fields.into_iter().flatten() {
            if !sensitive(key) && field["readOnly"] != true && !has_password(field) {
                whole.insert(key.clone(), sample(field, depth + 1)?);
            }
        }
        return (fields.is_some() || !whole.is_empty()).then_some(Value::Object(whole));
    }
    match text(&schema["type"]) {
        "string" => Some(json!("example")),
        "integer" | "number" => Some(json!(1)),
        "boolean" => Some(json!(true)),
        "object" => Some(json!({})),
        "array" => Some(json!([sample(&schema["items"], depth + 1)?])),
        _ => None,
    }
}

/// A message of this shape: its own example, or one made from the schema. Never a credential.
pub(in crate::api::import) fn invented(example: Option<&Value>, schema: &Value) -> Option<Value> {
    example
        .filter(|v| !contains_credentials(v) && !has_password(schema))
        .cloned()
        .or_else(|| sample(schema, 0))
}

/// Fills the body and says how far it is a guess.
fn body(request: &mut Request, op: &Value, warnings: &mut Vec<String>) -> Option<&'static str> {
    let mut note = None;
    let media = &op["requestBody"]["content"]["application/json"];
    let schema = &media["schema"];
    let example = media.get("example").or_else(|| schema.get("example"));
    let body = example
        .filter(|v| !contains_credentials(v) && !has_password(schema))
        .cloned()
        .or_else(|| {
            if !schema["properties"].is_object() && !schema["allOf"].is_array() {
                return None;
            }
            let example = sample(schema, 0)?;
            warn(
                warnings,
                "Review inferred JSON examples. Sensitive fields are omitted.",
            );
            note = Some("The JSON body is inferred from its schema.");
            Some(example)
        });
    if let Some(body) = body {
        request.body = body.to_string();
    } else {
        warn(
            warnings,
            "Supply a body for missing, sensitive or unsupported JSON examples.",
        );
        note = Some("The JSON body is missing.");
    }
    note
}
