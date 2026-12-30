//! One self-contained OpenAPI 3 document. Follows only references into the same file.
use super::super::{EXPANSION_LIMIT, Value, text, warn};
use serde_json::{Map, json};

const REMOTE: &str = "Skipped OpenAPI references outside this file, or that repeat themselves.";

struct Resolver<'a> {
    doc: &'a Value,
    bytes: usize,
    skipped: bool,
}

impl Resolver<'_> {
    fn resolve(&mut self, value: &Value, trail: &mut Vec<String>) -> Result<Value, String> {
        self.bytes += match value {
            Value::String(text) => text.len(),
            _ => 8,
        };
        if self.bytes > EXPANSION_LIMIT {
            return Err("Import expands beyond 8 MiB of references. Split the definition.".into());
        }
        match value {
            Value::Object(fields) => {
                if let Some(target) = fields.get("$ref").and_then(Value::as_str) {
                    let found = target.strip_prefix('#').and_then(|p| self.doc.pointer(p));
                    let Some(found) = found.filter(|_| !trail.iter().any(|t| t == target)) else {
                        self.skipped = true;
                        return Ok(json!({"$ref":""}));
                    };
                    trail.push(target.into());
                    let value = self.resolve(found, trail);
                    trail.pop();
                    return value;
                }
                let mut out = Map::new();
                for (key, value) in fields {
                    self.bytes += key.len();
                    out.insert(key.clone(), self.resolve(value, trail)?);
                }
                Ok(Value::Object(out))
            }
            Value::Array(items) => items.iter().map(|v| self.resolve(v, trail)).collect(),
            other => Ok(other.clone()),
        }
    }
}

/// Swagger 2.0 keeps the body among the parameters, and the server in three fields.
fn upgrade(doc: &Value, paths: &mut Value) {
    let consumes = |op: &Value| {
        let types = op.get("consumes").unwrap_or(&doc["consumes"]);
        text(&types[0]).to_owned()
    };
    for item in paths.as_object_mut().into_iter().flat_map(Map::values_mut) {
        let shared = item["parameters"].as_array().cloned().unwrap_or_default();
        for (method, op) in item.as_object_mut().into_iter().flatten() {
            if !crate::api::model::openapi_method(method) || !op.is_object() {
                continue;
            }
            let own = op["parameters"].as_array().cloned().unwrap_or_default();
            let body = own.iter().chain(&shared).find(|p| p["in"] == "body");
            let form = own.iter().chain(&shared).any(|p| p["in"] == "formData");
            let media = match consumes(op) {
                kind if form => kind,
                kind if kind.is_empty() => "application/json".into(),
                kind => kind,
            };
            if let Some(body) = body {
                op["requestBody"] = json!({"content":{media:{"schema":body["schema"]}}});
            } else if form {
                op["requestBody"] = json!({"content":{media:{}}});
            }
        }
        let own = item.as_object_mut().into_iter().flat_map(Map::values_mut);
        for node in own {
            let list = if node.is_array() {
                Some(node)
            } else {
                node.get_mut("parameters")
            };
            if let Some(list) = list.and_then(Value::as_array_mut) {
                list.retain(|p| p["in"] != "body" && p["in"] != "formData");
                for param in list {
                    param["schema"] = json!({"type":param["type"]});
                }
            }
        }
    }
}

pub(super) fn normalize(doc: &Value, warnings: &mut Vec<String>) -> Result<Value, String> {
    let mut resolver = Resolver {
        doc,
        bytes: 0,
        skipped: false,
    };
    let mut paths = resolver.resolve(&doc["paths"], &mut vec![])?;
    let old = doc.get("swagger").is_some();
    let schemes = if old {
        &doc["securityDefinitions"]
    } else {
        &doc["components"]["securitySchemes"]
    };
    let mut schemes = resolver.resolve(schemes, &mut vec![])?;
    let mut servers = doc["servers"].clone();
    if resolver.skipped {
        warn(warnings, REMOTE);
    }
    if old {
        upgrade(doc, &mut paths);
        for scheme in schemes
            .as_object_mut()
            .into_iter()
            .flat_map(Map::values_mut)
        {
            if scheme["type"] == "basic" {
                *scheme = json!({"type":"http","scheme":"basic"});
            }
        }
        let base = text(&doc["basePath"]);
        let secure = doc["schemes"]
            .as_array()
            .is_none_or(|all| all.iter().any(|s| s == "https"));
        let scheme = if secure { "https" } else { "http" };
        servers = match text(&doc["host"]) {
            "" => json!([{"url":base}]),
            host => json!([{"url":format!("{scheme}://{host}{base}")}]),
        };
    }
    Ok(json!({
        "openapi":"3.0.0", "info":doc["info"], "servers":servers, "paths":paths,
        "security":doc["security"], "components":{"securitySchemes":schemes},
    }))
}
