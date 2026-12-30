//! Only declarative inputs. Never follow references or copy credential examples.
use super::{Request, Value, text, warn};
use crate::api::import::contains_credentials;
use crate::api::{Auth, Check, Pair, model::token, sensitive, store::API_KEY_NOTE};
use serde_json::json;

fn header(key: &str, value: &str) -> Pair {
    Pair {
        key: key.into(),
        value: value.into(),
        enabled: true,
        description: String::new(),
    }
}

pub(super) fn prepare(
    request: &mut Request,
    doc: &Value,
    item: &Value,
    op: &Value,
    warnings: &mut Vec<String>,
) {
    let mut hints = Vec::new();
    let mut parameters = std::collections::HashSet::new();
    for node in [op, item] {
        for param in node["parameters"].as_array().into_iter().flatten() {
            let name = text(&param["name"]);
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
            {
                warn(warnings, "Skipped unsupported or referenced parameters.");
                continue;
            }
            let input = format!("{{{{{name}}}}}");
            if !parameters.insert((text(&param["in"]), name)) {
                continue;
            }
            match text(&param["in"]) {
                "path" => (),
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
    request.description = if hints.is_empty() {
        String::new()
    } else {
        format!("Supply {} before sending.", hints.join(", "))
    };
    auth(request, doc, op, warnings);
    if op.get("requestBody").is_some() {
        body(request, op, warnings);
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
}

fn auth(request: &mut Request, doc: &Value, op: &Value, warnings: &mut Vec<String>) {
    if let Some(requirements) = op
        .get("security")
        .unwrap_or(&doc["security"])
        .as_array()
        .filter(|s| !s.is_empty())
    {
        let scheme = requirements[0]
            .as_object()
            .filter(|o| o.len() == 1 && requirements.len() == 1)
            .and_then(|o| o.keys().next())
            .map(|name| &doc["components"]["securitySchemes"][name]);
        let auth = match scheme {
            Some(s) if s["type"] == "http" && text(&s["scheme"]).eq_ignore_ascii_case("bearer") => {
                Some(header("Authorization", "Bearer {{token}}"))
            }
            Some(s) if s["type"] == "apiKey" && s["in"] == "header" && token(text(&s["name"])) => {
                let mut row = header(text(&s["name"]), "{{apiKey}}");
                row.description = API_KEY_NOTE.into();
                Some(row)
            }
            _ => None,
        };
        if let Some(auth) = auth {
            request.headers.push(auth);
        } else {
            request.auth = Some(Auth::Blocked);
            warn(
                warnings,
                "Choose authorization for unsupported security requirements before sending.",
            );
        }
    }
}

fn body(request: &mut Request, op: &Value, warnings: &mut Vec<String>) {
    let media = &op["requestBody"]["content"]["application/json"];
    let schema = &media["schema"];
    let example = media.get("example").or_else(|| schema.get("example"));
    let body = example
        .filter(|v| !contains_credentials(v))
        .cloned()
        .or_else(|| {
            let fields = schema["properties"].as_object()?;
            let mut example = json!({});
            for (key, field) in fields {
                if sensitive(key) || field["readOnly"] == true {
                    continue;
                }
                example[key] = match text(&field["type"]) {
                    "string" => json!("example"),
                    "integer" | "number" => json!(1),
                    "boolean" => json!(true),
                    _ => return None,
                };
            }
            warn(
                warnings,
                "Review inferred JSON examples. Sensitive fields are omitted.",
            );
            Some(example)
        });
    if let Some(body) = body {
        request.body = body.to_string();
        request
            .headers
            .push(header("Content-Type", "application/json"));
    } else {
        warn(
            warnings,
            "Supply a body for missing, sensitive or unsupported JSON examples.",
        );
    }
}
