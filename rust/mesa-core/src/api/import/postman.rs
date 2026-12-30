use super::events::Events;
use super::{
    Budget, Collection, Pair, Request, Settings, Value, address, id, placeholder, secret_in,
    sensitive, text, warn,
};

use crate::api::store::{credential_header, credential_names};

const CLEARED: &str = "Cleared and disabled literal credentials. Supply them at runtime.";

pub(super) fn collection(doc: &Value, warnings: &mut Vec<String>) -> Result<Collection, String> {
    let mut requests = vec![];
    items(
        doc,
        &mut String::new(),
        &mut requests,
        warnings,
        &mut Budget::default(),
        false,
        &Events::default(),
    )?;
    let names = credential_names(&requests);
    let mut variables = pairs(&doc["variable"], warnings);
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
        name: doc["info"]["name"]
            .as_str()
            .unwrap_or("Imported collection")
            .into(),
        description: text(&doc["info"]["description"]).into(),
        variables,
        requests,
    })
}

pub(super) fn pairs(rows: &Value, warnings: &mut Vec<String>) -> Vec<Pair> {
    let Some(rows) = rows.as_array() else {
        if !rows.is_null() {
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
            warn(warnings, "Skipped unnamed headers or variables.");
            continue;
        }
        let mut value = match &row["value"] {
            Value::String(s) => s.clone(),
            Value::Number(_) | Value::Bool(_) => row["value"].to_string(),
            Value::Null => String::new(),
            _ => {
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

fn omitted(node: &Value, warnings: &mut Vec<String>) {
    if node.get("auth").is_some() {
        warn(
            warnings,
            "Choose authorization for requests with Postman authentication before sending.",
        );
    }
    if node.get("protocolProfileBehavior").is_some() {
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
    inherited_events: &Events,
) -> Result<(), String> {
    let needs_auth = |node: &Value, inherited| match node["auth"]["type"].as_str() {
        Some("noauth") => false,
        None | Some("inherit") if node["auth"].is_null() || node["auth"]["type"] == "inherit" => {
            inherited
        }
        _ => true,
    };
    let inherited = needs_auth(node, inherited);
    omitted(node, warnings);
    let events = inherited_events.inherit(node);
    for item in node["item"].as_array().into_iter().flatten() {
        let name = item["name"].as_str().unwrap_or("Untitled");
        if item["item"].is_array() {
            let start = folder.len();
            if start != 0 {
                folder.push('/');
            }
            folder.push_str(name);
            if item.get("variable").is_some() {
                warn(warnings, "Skipped folder variables.");
            }
            items(item, folder, requests, warnings, budget, inherited, &events)?;
            folder.truncate(start);
            continue;
        }
        omitted(item, warnings);
        let request = &item["request"];
        omitted(request, warnings);
        let url = &request["url"];
        let raw = request
            .as_str()
            .or_else(|| url.as_str())
            .or_else(|| url["raw"].as_str());
        let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
            warn(warnings, "Skipped requests without a raw URL.");
            continue;
        };
        if url.get("variable").is_some() || item.get("variable").is_some() {
            warn(warnings, "Skipped request and URL variables.");
        }
        if item["response"].as_array().is_some_and(|r| !r.is_empty()) {
            warn(warnings, "Skipped saved responses.");
        }
        let description = request.get("description").unwrap_or(&item["description"]);
        let url = address(raw, warnings);
        if url.is_empty() {
            continue;
        }
        let events = events.inherit(item).inherit(request);
        let requires_script = events.hooks.blocked.is_some();
        if let Some(reason) = events.hooks.blocked {
            warn(warnings, reason.message());
        } else if !events.hooks.empty() || !events.checks.is_empty() {
            warn(
                warnings,
                "Converted Postman events to bounded checks and runner operations. Script source was discarded.",
            );
        }
        budget.request(
            folder.len() + events.checks.len() * 32 + if events.hooks.empty() { 0 } else { 512 },
        )?;
        let body = body(&request["body"], warnings);
        let mut headers = pairs(&request["header"], warnings);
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
            client: None,
            id: id()?,
            name: name.replace(raw, &url),
            folder: folder.clone(),
            method: request["method"]
                .as_str()
                .unwrap_or("GET")
                .to_ascii_uppercase(),
            url,
            headers,
            body,
            description: text(description).into(),
            settings: Settings::default(),
            auth: needs_auth(request, needs_auth(item, inherited))
                .then_some(crate::api::Auth::Blocked),
            checks: events.checks,
            params: vec![],
            body_draft: None,
            requires_script,
            runner_hooks: events.hooks,
        });
    }
    Ok(())
}

fn body(body: &Value, warnings: &mut Vec<String>) -> String {
    if body.is_null() {
        return String::new();
    }
    if body["disabled"] == true || body["mode"] != "raw" || !body["raw"].is_string() {
        warn(warnings, "Skipped disabled or non-raw request bodies.");
        return String::new();
    }
    let raw = text(&body["raw"]);
    let sensitive_body = serde_json::from_str::<Value>(raw)
        .map_or_else(|_| sensitive(raw), |json| contains_credentials(&json));
    if sensitive_body || secret_in(raw.as_bytes()).is_some() {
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
