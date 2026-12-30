use super::{Budget, Collection, Request, Settings, Value, address, id, text, warn};

pub(super) fn collection(doc: &Value, warnings: &mut Vec<String>) -> Result<Collection, String> {
    let paths = doc["paths"].as_object().ok_or("Expected OpenAPI paths.")?;
    let mut requests = vec![];
    let mut budget = Budget::default();
    if doc.get("components").is_some() || doc.get("security").is_some() {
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
        if item.get("$ref").is_some() {
            warn(
                warnings,
                "Skipped OpenAPI references. No references are resolved.",
            );
        }
        for (method, op) in operations {
            if !matches!(
                method.as_str(),
                "get" | "post" | "put" | "patch" | "delete" | "head" | "options" | "trace"
            ) {
                continue;
            }
            if !op.is_object() || op.get("$ref").is_some() {
                warn(
                    warnings,
                    "Skipped invalid or referenced OpenAPI operations.",
                );
                continue;
            }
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
            let server = [op, item, doc]
                .into_iter()
                .find_map(|node| node["servers"].as_array().filter(|s| !s.is_empty()));
            let base = match server {
                Some(servers) => {
                    if servers.len() > 1 || servers[0].get("variables").is_some() {
                        warn(
                            warnings,
                            "Used the first server and omitted server variable defaults.",
                        );
                    }
                    text(&servers[0]["url"])
                }
                None => "",
            };
            // Braces may double, and the fallback name repeats the path.
            budget.request(2 * base.len() + 3 * path.len() + 24)?;
            let base = if base.is_empty() || base.starts_with('/') {
                warn(warnings, "Set {{baseUrl}} for relative OpenAPI paths.");
                format!("{{baseUrl}}{base}")
            } else {
                base.into()
            };
            let url = format!("{}{path}", base.trim_end_matches('/'));
            let url = address(&url.replace('{', "{{").replace('}', "}}"), warnings);
            if url.is_empty() {
                continue;
            }
            let method = method.to_ascii_uppercase();
            let name = op["summary"]
                .as_str()
                .or_else(|| op["operationId"].as_str())
                .map_or_else(|| format!("{method} {path}"), str::to_owned);
            requests.push(Request {
                id: id()?,
                postman_id: None,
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
            });
        }
    }
    Ok(Collection {
        id: id()?,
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
