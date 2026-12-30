use super::{Budget, Collection, Request, Settings, Value, address, id, text, warn};

mod inputs;

pub(in crate::api) const RELATIVE: &str = "Set {{baseUrl}} for relative OpenAPI paths.";

pub(in crate::api) fn collection(
    doc: &Value,
    warnings: &mut Vec<String>,
    checkout: Option<&str>,
) -> Result<Collection, String> {
    if !doc["openapi"].as_str().is_some_and(|v| v.starts_with("3.")) {
        return Err(if checkout.is_some() {
            "Expected an OpenAPI 3 document."
        } else {
            super::UNSUPPORTED
        }
        .into());
    }
    let paths = doc["paths"].as_object().ok_or("Expected OpenAPI paths.")?;
    let mut requests = vec![];
    let mut budget = Budget::default();
    if checkout.is_none() && (doc.get("components").is_some() || doc.get("security").is_some()) {
        warn(
            warnings,
            "Skipped OpenAPI components and security settings.",
        );
    }
    if doc.get("webhooks").is_some() {
        warn(warnings, "Skipped OpenAPI webhooks.");
    }
    for (path, item) in paths {
        let Some(operations) = item.as_object().filter(|_| path.starts_with('/')) else {
            warn(warnings, "Skipped an invalid OpenAPI path.");
            continue;
        };
        if checkout.is_some() && path.contains(['?', '#']) {
            warn(warnings, "Skipped a path containing a query or fragment.");
            continue;
        }
        if item.get("$ref").is_some() {
            warn(
                warnings,
                "Skipped OpenAPI references. No references are resolved.",
            );
        }
        for (method, op) in operations {
            if !super::super::model::openapi_method(method) {
                continue;
            }
            if !op.is_object() || op.get("$ref").is_some() {
                warn(
                    warnings,
                    "Skipped invalid or referenced OpenAPI operations.",
                );
                continue;
            }
            if checkout.is_none() {
                if item.get("parameters").is_some() || op.get("parameters").is_some() {
                    warn(
                        warnings,
                        "Skipped parameter definitions. Fill in path variables before sending.",
                    );
                }
                if op.get("requestBody").is_some() {
                    warn(warnings, "Skipped OpenAPI request bodies.");
                }
                if ["security", "callbacks", "responses"]
                    .iter()
                    .any(|k| op.get(*k).is_some())
                {
                    warn(
                        warnings,
                        "Skipped OpenAPI security settings, callbacks and response definitions.",
                    );
                }
            }
            let (base, omitted) = server(doc, item, op);
            if omitted {
                warn(
                    warnings,
                    "Used the first server and omitted server variable defaults.",
                );
            }
            // Braces may double, and the fallback name repeats the path.
            let security = checkout.map(|_| inputs::Security::resolve(doc, op));
            let header_bytes = security.as_ref().map_or(0, inputs::Security::header_bytes);
            budget.request(2 * base.len() + 3 * path.len() + 24 + header_bytes)?;
            let base = if base.is_empty() || base.starts_with('/') {
                warn(warnings, RELATIVE);
                format!("{{baseUrl}}{base}")
            } else {
                base.into()
            };
            let url = join(&base, path);
            let url = address(&url.replace('{', "{{").replace('}', "}}"), warnings);
            if url.is_empty() {
                continue;
            }
            let method = method.to_ascii_uppercase();
            let name = op["summary"]
                .as_str()
                .or_else(|| op["operationId"].as_str())
                .filter(|s| {
                    checkout.is_none()
                        || (!s.trim().is_empty() && super::secret_in(s.as_bytes()).is_none())
                })
                .map_or_else(|| format!("{method} {path}"), str::to_owned);
            let mut request = Request {
                id: match checkout {
                    Some(key) => format!(
                        "{key}:{}",
                        crate::shared::hash::sha256(format!("{method} {path}").as_bytes())
                    ),
                    None => id()?,
                },
                postman_id: None,
                client: None,
                name,
                method,
                folder: text(&op["tags"][0]).into(),
                url,
                headers: vec![],
                body: String::new(),
                description: text(&op["description"]).into(),
                settings: Settings::default(),
                auth: None,
                checks: vec![],
                params: vec![],
                body_draft: None,
                requires_script: false,
                runner_hooks: Default::default(),
            };
            if let Some(security) = security {
                inputs::prepare(&mut request, security, item, op, warnings);
            }
            requests.push(request);
        }
    }
    Ok(Collection {
        origin: None,
        id: match checkout {
            Some(key) => key.to_owned(),
            None => id()?,
        },
        source: None,
        authorization: Default::default(),
        postman_id: None,
        name: doc["info"]["title"]
            .as_str()
            .unwrap_or("Imported API")
            .into(),
        description: text(&doc["info"]["description"]).into(),
        variables: vec![],
        requests,
    })
}

/// Operation and path servers take precedence over the document default.
pub(in crate::api) fn server<'a>(
    doc: &'a Value,
    item: &'a Value,
    op: &'a Value,
) -> (&'a str, bool) {
    let Some(servers) = [op, item, doc]
        .into_iter()
        .find_map(|node| node["servers"].as_array().filter(|s| !s.is_empty()))
    else {
        return ("", false);
    };
    (
        text(&servers[0]["url"]),
        servers.len() > 1 || servers[0].get("variables").is_some(),
    )
}

pub(in crate::api) fn join(base: &str, path: &str) -> String {
    format!("{}{path}", base.trim_end_matches('/'))
}

// Match a saved request against the effective route, never the server's authority or defaults.
pub(in crate::api) fn route(doc: &Value, item: &Value, op: &Value, path: &str) -> Option<String> {
    let (base, _) = server(doc, item, op);
    if base.len() > 8192 || path.len() > 8192 || base.contains(['?', '#', '\\']) {
        return None;
    }
    let prefix = if let Some(rest) = base
        .strip_prefix("//")
        .or_else(|| base.split_once("://").map(|(_, rest)| rest))
    {
        let end = rest.find('/').unwrap_or(rest.len());
        if end == 0 || rest[..end].contains('@') {
            return None;
        }
        &rest[end..]
    } else if base.is_empty() || base.starts_with('/') {
        base
    } else {
        return None;
    };
    Some(join(prefix, path))
}
