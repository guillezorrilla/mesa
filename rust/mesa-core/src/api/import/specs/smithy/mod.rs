//! A Smithy model with HTTP bindings, in the JSON its tools write. The IDL is read into the same.
pub(super) mod idl;
mod tokens;

use super::{EXPANSION_LIMIT, Import, Object, Value, json, text, warn};
use std::collections::HashSet;

fn traits<'a>(node: &'a Value, name: &str) -> &'a Value {
    &node["traits"][format!("smithy.api#{name}")]
}

fn short(id: &str) -> &str {
    id.rsplit_once('#').map_or(id, |(_, name)| name)
}

/// A chain of them is followed on the stack.
const MIXINS: usize = 256;

/// The members of a structure and its mixins, by name.
fn members<'a>(
    shapes: &'a Value,
    id: &str,
    seen: &mut HashSet<String>,
) -> Vec<(&'a str, &'a Value)> {
    if seen.len() >= MIXINS || !seen.insert(id.into()) {
        return vec![];
    }
    let shape = &shapes[id];
    let mut all = vec![];
    for mixin in shape["mixins"].as_array().into_iter().flatten() {
        all.extend(members(shapes, text(&mixin["target"]), seen));
    }
    let own = shape["members"].as_object().into_iter().flatten();
    all.extend(own.map(|(name, member)| (name.as_str(), member)));
    all
}

fn target(id: &str) -> Value {
    json!({"$ref":format!("#/components/schemas/{}", id.replace('~', "~0").replace('/', "~1"))})
}

fn fields(rows: &[(&str, &Value)]) -> Value {
    let properties: Object = rows
        .iter()
        .map(|(name, member)| {
            let name = traits(member, "jsonName").as_str().unwrap_or(name);
            (name.into(), target(text(&member["target"])))
        })
        .collect();
    json!({"type":"object","properties":properties})
}

fn schema(shapes: &Value, id: &str, shape: &Value) -> Value {
    let mut out = match text(&shape["type"]) {
        "structure" => fields(&members(shapes, id, &mut HashSet::new())),
        // Exactly one member is sent, so the first stands for it.
        "union" => {
            let rows = members(shapes, id, &mut HashSet::new());
            fields(&rows[..rows.len().min(1)])
        }
        "list" | "set" => json!({"type":"array","items":target(text(&shape["member"]["target"]))}),
        "map" | "document" => json!({"type":"object"}),
        "enum" => {
            let values: Vec<Value> = members(shapes, id, &mut HashSet::new())
                .into_iter()
                .map(|(name, member)| match traits(member, "enumValue") {
                    Value::Null => json!(name),
                    value => value.clone(),
                })
                .collect();
            json!({"type":"string","enum":values})
        }
        kind => simple(kind),
    };
    if !traits(shape, "sensitive").is_null() {
        out["format"] = json!("password");
    }
    out
}

fn simple(kind: &str) -> Value {
    match kind {
        "boolean" => json!({"type":"boolean"}),
        "byte" | "short" | "integer" | "long" | "bigInteger" | "intEnum" => {
            json!({"type":"integer"})
        }
        "float" | "double" | "bigDecimal" => json!({"type":"number"}),
        // The JSON protocols write a time as seconds since 1970.
        "timestamp" => json!({"type":"number"}),
        _ => json!({"type":"string"}),
    }
}

/// The shapes every model has without declaring them.
fn prelude() -> Object {
    const KINDS: [&str; 15] = [
        "String",
        "Boolean",
        "Byte",
        "Short",
        "Integer",
        "Long",
        "BigInteger",
        "Float",
        "Double",
        "BigDecimal",
        "Timestamp",
        "Blob",
        "Document",
        "Unit",
        "PrimitiveBoolean",
    ];
    let mut all = Object::new();
    for kind in KINDS {
        let plain = kind.trim_start_matches("Primitive");
        let lower = plain[..1].to_ascii_lowercase() + &plain[1..];
        let shape = match kind {
            "Document" | "Unit" => json!({"type":"object"}),
            _ => simple(&lower),
        };
        all.insert(format!("smithy.api#{kind}"), shape);
    }
    for kind in ["Integer", "Long", "Short", "Byte", "Float", "Double"] {
        let shape = all[&format!("smithy.api#{kind}")].clone();
        all.insert(format!("smithy.api#Primitive{kind}"), shape);
    }
    all
}

fn operation(shapes: &Value, id: &str, shape: &Value) -> Value {
    let input = text(&shape["input"]["target"]);
    let mut parameters = vec![];
    let mut rest = vec![];
    let mut payload = None;
    for (name, member) in members(shapes, input, &mut HashSet::new()) {
        let required = !traits(member, "required").is_null();
        let schema = target(text(&member["target"]));
        let mut place = |place: &str, name: &str, required: bool| {
            parameters
                .push(json!({"in":place,"name":name,"required":required,"schema":schema.clone()}));
        };
        if !traits(member, "httpLabel").is_null() {
            place("path", name, true);
        } else if let Some(name) = traits(member, "httpQuery").as_str() {
            place("query", name, required);
        } else if let Some(name) = traits(member, "httpHeader").as_str() {
            place("header", name, required);
        } else if !traits(member, "httpPayload").is_null() {
            payload = Some(schema);
        } else if traits(member, "httpQueryParams").is_null()
            && traits(member, "httpPrefixHeaders").is_null()
        {
            rest.push((name, member));
        }
    }
    let binding = traits(shape, "http");
    let status = binding["code"].as_u64().unwrap_or(200).to_string();
    let mut op = json!({"operationId":short(id),"summary":short(id),
        "description":traits(shape, "documentation"),
        "parameters":parameters,"responses":{status:null}});
    let body = payload.or_else(|| (!rest.is_empty()).then(|| fields(&rest)));
    if let Some(schema) = body.filter(|_| !matches!(text(&binding["method"]), "GET" | "HEAD")) {
        op["requestBody"] = json!({"content":{"application/json":{"schema":schema}}});
    }
    if !traits(shape, "optionalAuth").is_null() {
        op["security"] = json!([]);
    }
    op
}

/// How the service signs in, as one scheme of OpenAPI.
fn scheme(service: &Value) -> Option<Value> {
    let named = |name: &str| !traits(service, name).is_null();
    let key = traits(service, "httpApiKeyAuth");
    if named("httpBearerAuth") {
        Some(json!({"type":"http","scheme":"bearer"}))
    } else if named("httpBasicAuth") {
        Some(json!({"type":"http","scheme":"basic"}))
    } else if key.is_object() {
        Some(json!({"type":"apiKey","in":key["in"],"name":key["name"]}))
    } else {
        let all = service["traits"].as_object()?;
        let other = all
            .keys()
            .any(|name| name.starts_with("aws.auth#") || name.ends_with("Auth"));
        other.then(|| json!({"type":"unsupported"}))
    }
}

/// The protocols a service speaks, by their short names.
fn protocols(services: &[(&String, &Value)]) -> String {
    let named = services
        .iter()
        .filter_map(|(_, service)| service["traits"].as_object())
        .flat_map(|traits| traits.keys())
        .filter(|id| id.contains(".protocols#"))
        .map(|id| short(id));
    let all: std::collections::BTreeSet<&str> = named.collect();
    all.into_iter().collect::<Vec<_>>().join(", ")
}

pub(super) fn read(model: &Value, preview: &mut Import) -> Result<Value, String> {
    let warnings = &mut preview.warnings;
    let shapes = &model["shapes"];
    let all = || shapes.as_object().into_iter().flatten();
    let services: Vec<_> = all().filter(|(_, s)| s["type"] == "service").collect();
    if services.len() > 1 {
        warn(
            warnings,
            "This Smithy model has several services. Their operations are in one collection with the sign-in of the first.",
        );
    }
    // Many operations and shapes can take the members of one large mixin.
    let mut bytes = 0;
    let mut charged = |node: Value| {
        bytes += node.to_string().len();
        (bytes <= EXPANSION_LIMIT)
            .then_some(node)
            .ok_or("This definition expands beyond 8 MiB. Split it.")
    };
    let mut paths = Object::new();
    let mut unbound = 0;
    for (id, shape) in all().filter(|(_, shape)| shape["type"] == "operation") {
        let binding = traits(shape, "http");
        let method = text(&binding["method"]).to_ascii_lowercase();
        let uri = text(&binding["uri"]).to_owned();
        if !crate::api::model::openapi_method(&method) || !uri.starts_with('/') {
            unbound += 1;
            continue;
        }
        let op = charged(operation(shapes, id, shape))?;
        let item = paths.entry(uri).or_insert_with(|| json!({}));
        item[method] = op;
    }
    if unbound > 0 {
        let spoken = match protocols(&services) {
            names if names.is_empty() => String::new(),
            names => format!(" The service speaks {names}."),
        };
        let count = if unbound == 1 {
            "operation"
        } else {
            "operations"
        };
        let reason = format!(
            "{unbound} Smithy {count} without an HTTP binding (the http trait).{spoken} Mesa makes up no route for them."
        );
        if paths.is_empty() {
            return Err(format!("Nothing to import: {reason}"));
        }
        warn(warnings, &format!("Skipped {reason}"));
        *preview
            .unsupported
            .entry("Smithy operations without an HTTP binding".into())
            .or_default() += unbound;
    }
    let mut schemas = prelude();
    for (id, shape) in all() {
        schemas.insert(id.clone(), charged(schema(shapes, id, shape))?);
    }
    let (id, service) = services
        .first()
        .map_or(("Smithy API", &Value::Null), |(id, shape)| {
            (short(id), *shape)
        });
    let mut out = json!({
        "openapi":"3.0.0",
        "info":{"title":traits(service, "title").as_str().unwrap_or(id),
            "description":traits(service, "documentation")},
        "servers":[{"url":""}],"paths":paths,"components":{"schemas":schemas},
    });
    if let Some(scheme) = scheme(service) {
        out["components"]["securitySchemes"] = json!({"auth":scheme});
        out["security"] = json!([{"auth":[]}]);
    }
    Ok(out)
}
