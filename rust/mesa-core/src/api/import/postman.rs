use super::{
    Budget, Collection, Pair, Request, Settings, Value, address, id, placeholder, secret_in,
    sensitive, text, warn,
};

use crate::api::store::{credential_header, credential_names};

const CLEARED: &str = "Cleared and disabled literal credentials. Supply them at runtime.";

type Unsupported = std::collections::BTreeMap<String, usize>;

fn omit(unsupported: &mut Unsupported, kind: &str) {
    *unsupported.entry(kind.into()).or_default() += 1;
}

// Keep source identity separate from local IDs. Never echo an arbitrary export field as an ID.
pub(super) fn identity(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| crate::shared::hash::sha256(v.as_bytes()))
}

pub(super) fn collection(
    doc: &Value,
    warnings: &mut Vec<String>,
    unsupported: &mut Unsupported,
) -> Result<Collection, String> {
    let mut requests = vec![];
    items(
        doc,
        &mut String::new(),
        &mut requests,
        warnings,
        &mut Budget::default(),
        false,
        unsupported,
    )?;
    let names = credential_names(&requests);
    let mut variables = pairs(&doc["variable"], warnings, unsupported);
    for row in &mut variables {
        if names.contains(row.key.as_str()) && !row.value.is_empty() && !placeholder(&row.value) {
            warn(warnings, CLEARED);
            row.value.clear();
            row.enabled = false;
        }
    }
    Ok(Collection {
        id: id()?,
        source: None,
        authorization: Default::default(),
        postman_id: identity(&doc["info"]["_postman_id"]),
        name: doc["info"]["name"]
            .as_str()
            .unwrap_or("Imported collection")
            .into(),
        description: text(&doc["info"]["description"]).into(),
        variables,
        requests,
    })
}

pub(super) fn pairs(
    rows: &Value,
    warnings: &mut Vec<String>,
    unsupported: &mut Unsupported,
) -> Vec<Pair> {
    let Some(rows) = rows.as_array() else {
        if !rows.is_null() {
            omit(unsupported, "Unsupported header or variable lists");
            warn(
                warnings,
                "Skipped unsupported Postman headers or variables.",
            );
        }
        return vec![];
    };
    let mut pairs = vec![];
    for row in rows {
        let key = text(&row["key"]).trim();
        if key.is_empty() {
            omit(unsupported, "Unnamed headers or variables");
            warn(warnings, "Skipped unnamed headers or variables.");
            continue;
        }
        let mut value = match &row["value"] {
            Value::String(s) => s.clone(),
            Value::Number(_) | Value::Bool(_) => row["value"].to_string(),
            Value::Null => String::new(),
            _ => {
                omit(unsupported, "Structured values");
                warn(warnings, "Omitted structured variable values.");
                String::new()
            }
        };
        let token = value.trim().split_once(' ').and_then(|(scheme, token)| {
            (scheme.eq_ignore_ascii_case("bearer") || scheme.eq_ignore_ascii_case("basic"))
                .then_some(token)
        });
        let literal = !placeholder(&value);
        let credential = credential_header(key, text(&row["description"]))
            || row["type"] == "secret"
            || token.is_some();
        let mut enabled = row["disabled"] != true && row["enabled"] != false;
        if !value.is_empty()
            && (literal && credential
                || secret_in(value.as_bytes()).is_some()
                || value.contains("://") && address(&value, warnings) != value)
        {
            warn(warnings, CLEARED);
            value.clear();
            enabled = false;
        }
        pairs.push(Pair {
            key: key.into(),
            value,
            enabled,
            description: text(&row["description"]).into(),
        });
    }
    pairs
}

fn omitted(node: &Value, warnings: &mut Vec<String>, unsupported: &mut Unsupported) {
    for event in node["event"].as_array().into_iter().flatten() {
        let kind = if event["disabled"] == true || event["script"]["disabled"] == true {
            "Disabled scripts"
        } else {
            "Scripts"
        };
        omit(unsupported, kind);
    }
    if let Some(examples) = node["response"].as_array().filter(|r| !r.is_empty()) {
        *unsupported.entry("Saved examples".into()).or_default() += examples.len();
        warn(warnings, "Skipped saved responses.");
    }
    if node["event"]
        .as_array()
        .is_some_and(|events| !events.is_empty())
    {
        warn(warnings, "Skipped Postman scripts and tests.");
    }
    if !node["auth"].is_null() {
        omit(unsupported, "Authentication settings");
        warn(
            warnings,
            "Skipped Postman authentication, including inherited settings. Relink credentials before sending.",
        );
    }
    if node.get("protocolProfileBehavior").is_some() {
        omit(unsupported, "Custom request settings");
        warn(warnings, "Used default request settings.");
    }
}

fn items(
    node: &Value,
    folder: &mut String,
    requests: &mut Vec<Request>,
    warnings: &mut Vec<String>,
    budget: &mut Budget,
    inherited: bool,
    unsupported: &mut Unsupported,
) -> Result<(), String> {
    let needs_auth = |node: &Value, inherited| match node["auth"]["type"].as_str() {
        Some("noauth") => false,
        None | Some("inherit") if node["auth"].is_null() || node["auth"]["type"] == "inherit" => {
            inherited
        }
        _ => true,
    };
    let inherited = needs_auth(node, inherited);
    omitted(node, warnings, unsupported);
    for item in node["item"].as_array().into_iter().flatten() {
        let name = item["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Untitled");
        if item["item"].is_array() {
            let start = folder.len();
            if start != 0 {
                folder.push('/');
            }
            folder.push_str(name);
            if item.get("variable").is_some() {
                omit(unsupported, "Folder variable lists");
                warn(warnings, "Skipped folder variables.");
            }
            items(item, folder, requests, warnings, budget, inherited, unsupported)?;
            folder.truncate(start);
            continue;
        }
        omitted(item, warnings, unsupported);
        let request = &item["request"];
        omitted(request, warnings, unsupported);
        let url = &request["url"];
        let raw = request
            .as_str()
            .or_else(|| url.as_str())
            .or_else(|| url["raw"].as_str());
        let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
            omit(unsupported, "Requests without URLs");
            warn(warnings, "Skipped requests without a raw URL.");
            continue;
        };
        if url.get("variable").is_some() || item.get("variable").is_some() {
            omit(unsupported, "Request or URL variable lists");
            warn(warnings, "Skipped request and URL variables.");
        }
        let description = request.get("description").unwrap_or(&item["description"]);
        let url = address(raw, warnings);
        if url.is_empty() {
            omit(unsupported, "Requests with unsafe URLs");
            continue;
        }
        let method = request["method"]
            .as_str()
            .unwrap_or("GET")
            .to_ascii_uppercase();
        if !crate::api::model::token(&method) {
            omit(unsupported, "Requests with invalid methods");
            warn(warnings, "Skipped requests with invalid HTTP methods.");
            continue;
        }
        budget.request(folder.len())?;
        let body = body(&request["body"], warnings, unsupported);
        let mut headers = pairs(&request["header"], warnings, unsupported);
        if !body.is_empty()
            && request["body"]["options"]["raw"]["language"] == "json"
            && !headers
                .iter()
                .any(|h| h.enabled && h.key.eq_ignore_ascii_case("content-type"))
        {
            headers.push(Pair {
                key: "Content-Type".into(),
                value: "application/json".into(),
                enabled: true,
                description: String::new(),
            });
        }
        requests.push(Request {
            id: id()?,
            postman_id: identity(&item["id"]),
            name: name.replace(raw, &url),
            folder: folder.clone(),
            method,
            url,
            headers,
            body,
            description: text(description).into(),
            settings: Settings::default(),
            auth: needs_auth(request, needs_auth(item, inherited))
                .then_some(crate::api::Auth::Blocked),
            checks: vec![],
            params: vec![],
            body_draft: None,
        });
    }
    Ok(())
}

fn body(body: &Value, warnings: &mut Vec<String>, unsupported: &mut Unsupported) -> String {
    if body.is_null() {
        return String::new();
    }
    if body["disabled"] == true || body["mode"] != "raw" || !body["raw"].is_string() {
        omit(unsupported, "Disabled or non-raw bodies");
        warn(warnings, "Skipped disabled or non-raw request bodies.");
        return String::new();
    }
    let raw = text(&body["raw"]);
    let sensitive_body = serde_json::from_str::<Value>(raw)
        .map_or_else(|_| sensitive(raw), |json| contains_credentials(&json));
    if sensitive_body || secret_in(raw.as_bytes()).is_some() {
        omit(unsupported, "Bodies with possible credentials");
        warn(
            warnings,
            "Skipped request bodies that may contain credentials.",
        );
        return String::new();
    }
    raw.into()
}

fn contains_credentials(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.iter().any(|(key, value)| {
            sensitive(key) && !value.as_str().is_some_and(placeholder)
                || contains_credentials(value)
        }),
        Value::Array(values) => values.iter().any(contains_credentials),
        Value::String(s) => {
            secret_in(s.as_bytes()).is_some()
                || s.trim_start().to_ascii_lowercase().starts_with("bearer ")
        }
        _ => false,
    }
}
