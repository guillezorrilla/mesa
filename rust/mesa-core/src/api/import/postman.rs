mod body;
pub(super) use body::field;
mod examples;
mod parts;

use super::events::Events;
use super::{
    Budget, Collection, Pair, Request, Settings, Value, address, id, placeholder, secret_in, text,
    warn,
};

use crate::api::{Import, ImportResource, store::credential_header};

pub(super) const CLEARED: &str =
    "Cleared and disabled literal credentials. Supply them at runtime.";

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

pub(super) fn collection(doc: &Value, preview: &mut Import) -> Result<Collection, String> {
    let mut description = text(&doc["info"]["description"]).to_owned();
    let mut requests = vec![];
    let mut traversal = Traversal::default();
    items(
        doc,
        "collection",
        &mut requests,
        &mut description,
        preview,
        &mut traversal,
        &Inherited {
            auth: None,
            events: Events::default(),
            settings: parts::postman_settings(),
        },
    )?;
    let warnings = &mut preview.warnings;
    if traversal.extension_paths > 0 {
        warn(
            warnings,
            "Custom Postman fields will be skipped. Keep the original file if you need them.",
        );
    }
    let variables = pairs(&doc["variable"], warnings, &mut preview.unsupported);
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

/// The node that decides authorization and the kind it names.
type AuthNode<'a> = (&'a Value, &'a str);

fn auth(node: &Value) -> Option<AuthNode<'_>> {
    match node["auth"]["type"].as_str() {
        Some("inherit") => None,
        None if !node["auth"].is_null() => Some((node, "unknown")),
        kind => kind.map(|kind| (node, kind)),
    }
}

struct Inherited<'a> {
    auth: Option<AuthNode<'a>>,
    events: Events,
    settings: Settings,
}

fn omitted(
    node: &Value,
    scope: &str,
    preview: &mut Import,
    description: &mut String,
) -> Result<(), String> {
    let warnings = &mut preview.warnings;
    let unsupported = &mut preview.unsupported;
    let mut record = |kind: &str, status: &str| -> Result<(), String> {
        if preview.resources.len() >= super::REQUEST_LIMIT {
            return Err(
                "Split the collection into at most 10000 scripts, auth settings and examples."
                    .into(),
            );
        }
        preview.resources.push(ImportResource {
            scope: scope.into(),
            kind: kind.into(),
            status: status.into(),
        });
        Ok(())
    };
    for event in node["event"].as_array().into_iter().flatten() {
        if event["disabled"] != true && event["script"]["disabled"] != true {
            record("Script source", "Skipped")?;
            continue;
        }
        record("Disabled script marker", "Preserved inertly")?;
        // Keep a bounded inventory of stages, never executable text or arbitrary labels.
        let stage = match event["listen"].as_str() {
            Some("prerequest") => "pre-request",
            Some("test") => "test",
            _ => "unknown stage",
        };
        let note = format!("Postman script omitted ({scope}, {stage}, disabled).");
        warn(warnings, &note);
        // Warnings collapse repeated messages. Keep one inert marker per source event.
        if !description.is_empty() {
            description.push('\n');
        }
        description.push_str(&note);
    }
    if let Some(saved) = node["response"].as_array().filter(|r| !r.is_empty()) {
        let kept = examples::read(node)?.len();
        for index in 0..saved.len() {
            let status = if index < kept {
                "Imported"
            } else {
                "Unsupported"
            };
            record("Saved example", status)?;
        }
        if kept > 0 {
            warn(
                warnings,
                "Kept saved examples. Private headers and fields were masked.",
            );
        }
        if kept < saved.len() {
            *unsupported.entry("Saved examples".into()).or_default() += saved.len() - kept;
            warn(
                warnings,
                "Skipped saved responses that are not text or too large.",
            );
        }
    }
    if !node["auth"].is_null()
        && !matches!(auth(node), Some((_, "noauth")))
        && node["auth"]["type"] != "inherit"
    {
        record("Authorization", "Requires access")?;
        warn(
            warnings,
            "Removed Postman credentials. Review inherited authentication before sending.",
        );
    }
    Ok(())
}

#[derive(Default)]
struct Traversal {
    folder: String,
    budget: Budget,
    extension_paths: usize,
}

impl Traversal {
    fn extensions(&mut self, node: &Value, path: &str, unsupported: &mut Unsupported) {
        let Some(fields) = node.as_object() else {
            return;
        };
        let count = fields.keys().filter(|key| key.starts_with("x-")).count();
        if count == 0 {
            return;
        }
        // Only structural indexes are safe to report. Bound the number of generated paths.
        let label = if self.extension_paths < 32 {
            self.extension_paths += 1;
            format!("custom fields at {path}")
        } else {
            "custom fields at other paths".into()
        };
        *unsupported.entry(label).or_default() += count;
    }
}

fn items<'a>(
    node: &'a Value,
    path: &str,
    requests: &mut Vec<Request>,
    description: &mut String,
    preview: &mut Import,
    traversal: &mut Traversal,
    above: &Inherited<'a>,
) -> Result<(), String> {
    traversal.extensions(node, path, &mut preview.unsupported);
    omitted(
        node,
        if traversal.folder.is_empty() {
            "collection"
        } else {
            "folder"
        },
        preview,
        description,
    )?;
    let inherited = Inherited {
        auth: auth(node).or(above.auth),
        events: above.events.inherit(node),
        settings: parts::settings(
            node,
            &above.settings,
            &mut preview.warnings,
            &mut preview.unsupported,
        ),
    };
    for (index, item) in node["item"].as_array().into_iter().flatten().enumerate() {
        let item_path = format!("{path}/item/{index}");
        let name = item["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Untitled");
        if item["item"].is_array() {
            let start = traversal.folder.len();
            if start != 0 {
                traversal.folder.push('/');
            }
            traversal.folder.push_str(name);
            if item.get("variable").is_some() {
                omit(&mut preview.unsupported, "Folder variable lists");
                warn(&mut preview.warnings, "Skipped folder variables.");
            }
            items(
                item,
                &item_path,
                requests,
                description,
                preview,
                traversal,
                &inherited,
            )?;
            traversal.folder.truncate(start);
            continue;
        }
        traversal.extensions(item, &item_path, &mut preview.unsupported);
        omitted(item, "request", preview, description)?;
        let request = &item["request"];
        traversal.extensions(
            request,
            &format!("{item_path}/request"),
            &mut preview.unsupported,
        );
        omitted(request, "request", preview, description)?;
        let warnings = &mut preview.warnings;
        let unsupported = &mut preview.unsupported;
        let source = &request["url"];
        let raw = request
            .as_str()
            .or_else(|| source.as_str())
            .or_else(|| source["raw"].as_str());
        let Some(raw) = raw.filter(|s| !s.trim().is_empty()) else {
            omit(unsupported, "Requests without URLs");
            warn(warnings, "Skipped requests without a raw URL.");
            continue;
        };
        if item.get("variable").is_some() {
            omit(unsupported, "Request variable lists");
            warn(warnings, "Skipped request variables.");
        }
        let description = request.get("description").unwrap_or(&item["description"]);
        let url = address(raw, warnings);
        if url.is_empty() {
            omit(unsupported, "Requests with unsafe URLs");
            continue;
        }
        let shown = name.replace(raw, &url);
        let url = parts::path(url, &source["variable"], unsupported);
        let params = parts::params(&url, &source["query"], warnings, unsupported);
        let method = request["method"]
            .as_str()
            .unwrap_or("GET")
            .to_ascii_uppercase();
        if !crate::api::model::token(&method) {
            omit(unsupported, "Requests with invalid methods");
            warn(warnings, "Skipped requests with invalid HTTP methods.");
            continue;
        }
        let events = inherited.events.inherit(item).inherit(request);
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
                    "Captured variables last for one collection run. Saved collection and environment values are never updated.",
                );
            }
        }
        traversal
            .budget
            .request(traversal.folder.len() + events.expansion_bytes())?;
        let body = body::read(&request["body"], warnings, unsupported);
        let mut headers = pairs(&request["header"], warnings, unsupported);
        let auth = auth(request)
            .or_else(|| auth(item))
            .or(inherited.auth)
            .and_then(|(node, kind)| parts::sign_in(node, kind).apply(&mut headers));
        if auth.is_some() {
            warn(
                warnings,
                "Choose an authorization type and supply credentials locally before sending.",
            );
        }
        body.header(&mut headers);
        let examples = examples::read(item)?;
        let settings = parts::settings(item, &inherited.settings, warnings, unsupported);
        let settings = parts::settings(request, &settings, warnings, unsupported);
        requests.push(Request {
            client: None,
            id: id()?,
            postman_id: identity(&item["id"]),
            name: shown,
            folder: traversal.folder.clone(),
            method,
            url,
            headers,
            body: body.text,
            description: text(description).into(),
            settings,
            auth,
            checks: events.checks,
            examples,
            params,
            body_draft: body.draft,
            requires_script,
            runner_hooks: events.hooks,
        });
    }
    Ok(())
}
