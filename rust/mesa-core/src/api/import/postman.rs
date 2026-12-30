use super::events::Events;
use super::{
    Budget, Collection, Pair, Request, Settings, Value, address, contains_credentials, id,
    placeholder, secret_in, sensitive, text, warn,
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
        unsupported,
        (None, &Events::default()),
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
    let mut description = text(&doc["info"]["description"]).to_owned();
    for note in warnings
        .iter()
        .filter(|w| w.starts_with("Postman script omitted"))
    {
        if !description.is_empty() {
            description.push('\n');
        }
        description.push_str(note);
    }
    Ok(Collection {
        origin: None,
        id: id()?,
        source: None,
        authorization: Default::default(),
        postman_id: identity(&doc["info"]["_postman_id"]),
        name: doc["info"]["name"]
            .as_str()
            .unwrap_or("Imported collection")
            .into(),
        description,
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

fn auth(node: &Value) -> Option<&str> {
    match node["auth"]["type"].as_str() {
        Some("inherit") => None,
        None if !node["auth"].is_null() => Some("unknown"),
        kind => kind,
    }
}

fn omitted(node: &Value, scope: &str, warnings: &mut Vec<String>, unsupported: &mut Unsupported) {
    for event in node["event"].as_array().into_iter().flatten() {
        if event["disabled"] != true && event["script"]["disabled"] != true {
            continue;
        }
        omit(unsupported, "Disabled scripts");
        // Keep a bounded inventory of stages, never executable text or arbitrary labels.
        let stage = match event["listen"].as_str() {
            Some("prerequest") => "pre-request",
            Some("test") => "test",
            _ => "unknown stage",
        };
        warn(
            warnings,
            &format!("Postman script omitted ({scope}, {stage}, disabled)."),
        );
    }
    if let Some(examples) = node["response"].as_array().filter(|r| !r.is_empty()) {
        *unsupported.entry("Saved examples".into()).or_default() += examples.len();
        warn(warnings, "Skipped saved responses.");
    }
    if !node["auth"].is_null()
        && !matches!(auth(node), Some("noauth"))
        && node["auth"]["type"] != "inherit"
    {
        omit(unsupported, "Authentication settings");
        warn(
            warnings,
            "Removed Postman credentials. Review inherited authentication before sending.",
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
    unsupported: &mut Unsupported,
    (inherited, inherited_events): (Option<&str>, &Events),
) -> Result<(), String> {
    omitted(
        node,
        if folder.is_empty() {
            "collection"
        } else {
            "folder"
        },
        warnings,
        unsupported,
    );
    let inherited = auth(node).or(inherited);
    let events = inherited_events.inherit(node);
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
            items(
                item,
                folder,
                requests,
                warnings,
                budget,
                unsupported,
                (inherited, &events),
            )?;
            folder.truncate(start);
            continue;
        }
        omitted(item, "request", warnings, unsupported);
        let request = &item["request"];
        omitted(request, "request", warnings, unsupported);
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
        let events = events.inherit(item).inherit(request);
        let requires_script = events.hooks.blocked.is_some();
        if let Some(reason) = events.hooks.blocked {
            omit(unsupported, "Requests blocked by unsupported scripts");
            warn(warnings, reason.message());
        } else if !events.hooks.empty() || !events.checks.is_empty() {
            warn(
                warnings,
                "Converted Postman events to checks and runner operations. Script source was discarded.",
            );
            if events.hooks.output.is_some() {
                warn(
                    warnings,
                    "Captured variables are available only to the next request in this row. Collection values are never updated.",
                );
            }
        }
        budget.request(
            folder.len() + events.checks.len() * 32 + if events.hooks.empty() { 0 } else { 512 },
        )?;
        let body = body(&request["body"], warnings, unsupported);
        let mut headers = pairs(&request["header"], warnings, unsupported);
        let auth = auth(request).or_else(|| auth(item)).or(inherited);
        let template = match auth {
            Some("bearer") => Some("Bearer {{token}}"),
            Some("basic") => Some("Basic {{credentials}}"),
            _ => None,
        };
        if let Some(value) = template
            && !headers
                .iter()
                .any(|h| h.key.eq_ignore_ascii_case("authorization"))
        {
            headers.push(Pair {
                key: "Authorization".into(),
                value: value.into(),
                enabled: false,
                description: "Relink this Postman authorization before enabling it.".into(),
            });
            warn(
                warnings,
                "Choose an authorization type and supply credentials locally before sending.",
            );
        }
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
            postman_id: identity(&item["id"]),
            name: name.replace(raw, &url),
            folder: folder.clone(),
            method,
            url,
            headers,
            body,
            description: text(description).into(),
            settings: Settings::default(),
            auth: auth
                .is_some_and(|kind| kind != "noauth")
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
    let sensitive_body = serde_json::from_str::<Value>(raw).map_or_else(
        |_| {
            sensitive(raw)
                || url::form_urlencoded::parse(raw.as_bytes())
                    .any(|(k, v)| sensitive(&k) && !placeholder(&v))
        },
        |json| contains_credentials(&json),
    );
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
