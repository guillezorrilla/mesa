//! Insomnia exports: version 4 as one list with parents, version 5 as a tree.
use super::{Found, Map, Read, Value, collection, json, raw_body, row, script, sign_in, text};

pub(super) fn read(doc: &Value) -> Option<Read> {
    if doc["_type"] == "export" && doc["resources"].is_array() {
        if doc["__export_format"].as_u64() != Some(4) {
            return Some(Err("Export from Insomnia again as version 4 or 5.".into()));
        }
        return Some(flat(doc));
    }
    let kind = doc["type"].as_str()?;
    if !kind.contains(".insomnia.rest/5.") {
        return None;
    }
    let mut found = Found::default();
    let mut variables = vec![];
    environments(&doc["environments"], &mut variables, &mut found);
    if kind.starts_with("collection.") {
        let items = items(&doc["collection"], &[], &mut found);
        found.omit("Cookies", rows(&doc["cookieJar"]["cookies"]).len());
        found.collections.push(collection(
            text(&doc["meta"]["id"]),
            text(&doc["name"]),
            text(&doc["meta"]["description"]),
            variables,
            items,
        ));
    } else if !variables.is_empty() {
        found
            .environments
            .push(json!({"id":doc["meta"]["id"],"name":doc["name"],"values":variables}));
    }
    Some(Ok(found))
}

fn rows(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// Version 4 as the tree version 5 writes, one per workspace.
fn flat(doc: &Value) -> Read {
    let mut children = std::collections::HashMap::<&str, Vec<&Value>>::new();
    for resource in rows(&doc["resources"]) {
        children
            .entry(text(&resource["parentId"]))
            .or_default()
            .push(resource);
    }
    fn below(
        id: &str,
        level: usize,
        children: &mut std::collections::HashMap<&str, Vec<&Value>>,
    ) -> Result<Vec<Value>, String> {
        if level > super::DEEPEST {
            return Err(super::DEEP.into());
        }
        // Taking each list once also ends a loop of parents.
        let mut found = vec![];
        for resource in children.remove(id).unwrap_or_default() {
            let mut node = resource.clone();
            node["meta"] = json!({"id":resource["_id"],"sortKey":resource["metaSortKey"]});
            if resource["_type"] == "request_group" {
                node["children"] =
                    Value::Array(below(text(&resource["_id"]), level + 1, children)?);
            } else if resource["_type"] == "environment" {
                node["subEnvironments"] =
                    Value::Array(below(text(&resource["_id"]), level + 1, children)?);
            }
            found.push(node);
        }
        Ok(found)
    }
    let mut found = Found::default();
    for workspace in rows(&doc["resources"])
        .iter()
        .filter(|r| r["_type"] == "workspace")
    {
        let (mut requests, mut variables) = (vec![], vec![]);
        for node in below(text(&workspace["_id"]), 0, &mut children)? {
            match text(&node["_type"]) {
                "request" | "request_group" | "grpc_request" | "websocket_request"
                | "socketio_request" | "mcp_request" => requests.push(node),
                "environment" => environments(&node, &mut variables, &mut found),
                "cookie_jar" => found.omit("Cookies", rows(&node["cookies"]).len()),
                "api_spec" => found.omit("API specifications", 1),
                "unit_test_suite" => found.omit("Unit test suites", 1),
                _ => found.omit("Other Insomnia resources", 1),
            }
        }
        let items = items(&Value::Array(requests), &[], &mut found);
        found.collections.push(collection(
            text(&workspace["_id"]),
            text(&workspace["name"]),
            text(&workspace["description"]),
            variables,
            items,
        ));
    }
    if found.collections.is_empty() {
        return Err("This Insomnia export has no collection.".into());
    }
    Ok(found)
}

/// The base environment sits under the chosen one, as a collection's variables do.
fn environments(node: &Value, base: &mut Vec<Value>, found: &mut Found) {
    if !node.is_object() {
        return;
    }
    fn flatten(data: &Value, above: &str, out: &mut Vec<Value>) {
        for (key, value) in data.as_object().into_iter().flatten() {
            let key = format!("{above}{key}");
            if value.is_object() {
                flatten(value, &format!("{key}."), out);
            } else {
                let (value, _) = value
                    .as_str()
                    .map_or_else(|| (value.to_string(), false), template);
                out.push(row(&key, &value, true));
            }
        }
    }
    flatten(&node["data"], "", base);
    for sub in rows(&node["subEnvironments"]) {
        let mut values = vec![];
        flatten(&sub["data"], "", &mut values);
        found
            .environments
            .push(json!({"id":sub["meta"]["id"],"name":sub["name"],"values":values}));
    }
}

fn items(nodes: &Value, above: &[Value], found: &mut Found) -> Vec<Value> {
    let mut nodes: Vec<&Value> = rows(nodes).iter().collect();
    nodes.sort_by(|a, b| {
        let key = |node: &Value| node["meta"]["sortKey"].as_f64().unwrap_or_default();
        key(a).total_cmp(&key(b))
    });
    let mut out = vec![];
    for node in nodes {
        let headers = super::headers(above, &pairs(&node["headers"]));
        let mut item = Map::new();
        item.insert("name".into(), node["name"].clone());
        item.insert("event".into(), events(node));
        if node["children"].is_array() {
            found.omit(
                "Folder variables",
                node["environment"].as_object().map_or(0, Map::len),
            );
            if let Some(auth) = auth(&node["authentication"]) {
                item.insert("auth".into(), auth);
            }
            item.insert(
                "item".into(),
                items(&node["children"], &headers, found).into(),
            );
            out.push(item.into());
            continue;
        }
        let url = text(&node["url"]);
        if !node["method"].is_string() || text(&node["_type"]).contains("_request") {
            found.omit("gRPC, WebSocket and other live requests", 1);
            continue;
        }
        if !super::fits(found, url, &headers) {
            break;
        }
        let mut request = json!({"method":node["method"],"header":headers,
            "url":json!({"raw":url,"query":pairs(&node["parameters"])}),
            "description":node["description"],"body":body(&node["body"])});
        request["url"]["variable"] = pairs(&node["pathParameters"]).into();
        if let Some(auth) = auth(&node["authentication"]) {
            request["auth"] = auth;
        }
        item.insert("id".into(), node["meta"]["id"].clone());
        item.insert("request".into(), request);
        let mut item = Value::Object(item);
        super::finish(&mut item, &[], &template);
        out.push(item);
    }
    out
}

fn events(node: &Value) -> Value {
    let scripts = &node["scripts"];
    [
        (
            "prerequest",
            [&scripts["preRequest"], &node["preRequestScript"]],
        ),
        (
            "test",
            [&scripts["afterResponse"], &node["afterResponseScript"]],
        ),
    ]
    .into_iter()
    .filter_map(|(stage, sources)| {
        let source = sources
            .into_iter()
            .map(text)
            .find(|s| !s.trim().is_empty())?;
        Some(script(stage, source))
    })
    .collect()
}

fn pairs(value: &Value) -> Vec<Value> {
    rows(value)
        .iter()
        .filter(|pair| !text(&pair["name"]).trim().is_empty())
        .map(|pair| {
            let mut found = row(
                text(&pair["name"]),
                text(&pair["value"]),
                pair["disabled"] != true,
            );
            found["description"] = pair["description"].clone();
            if pair["type"] == "file" {
                found["type"] = json!("file");
                found["src"] = pair["fileName"].clone();
            }
            found
        })
        .collect()
}

fn body(body: &Value) -> Value {
    let media = text(&body["mimeType"]);
    match media {
        "multipart/form-data" => json!({"mode":"formdata","formdata":pairs(&body["params"])}),
        "application/x-www-form-urlencoded" => {
            json!({"mode":"urlencoded","urlencoded":pairs(&body["params"])})
        }
        "application/graphql" => {
            json!({"mode":"graphql","graphql":serde_json::from_str::<Value>(text(&body["text"])).unwrap_or_default()})
        }
        _ if !text(&body["fileName"]).is_empty() => {
            json!({"mode":"file","file":{"src":body["fileName"]}})
        }
        _ if body["text"].is_string() => raw_body(text(&body["text"]), media),
        _ => Value::Null,
    }
}

/// None inherits from the folder.
fn auth(auth: &Value) -> Option<Value> {
    let kind = auth["type"].as_str()?;
    if auth["disabled"] == true {
        return Some(json!({"type":"noauth"}));
    }
    Some(match kind {
        "none" => json!({"type":"noauth"}),
        "bearer" if matches!(text(&auth["prefix"]), "" | "Bearer") => {
            sign_in("bearer", json!({"token":auth["token"]}))
        }
        "apikey" if auth["addTo"] == "header" => sign_in(
            "apikey",
            json!({"key":auth["key"],"value":auth["value"],"in":"header"}),
        ),
        "basic" | "digest" | "ntlm" => sign_in(kind, json!({})),
        "iam" => sign_in("awsv4", json!({})),
        "hawk" => sign_in("hawk", json!({"algorithm":auth["algorithm"]})),
        "oauth2" => sign_in("oauth2", json!({"headerPrefix":auth["tokenPrefix"]})),
        _ => sign_in("unsupported", json!({})),
    })
}

/// `{{ _.name }}` as `{{name}}`. Filters and `{% tags %}` need Insomnia.
fn template(text: &str) -> (String, bool) {
    let (out, computed) = super::variables(text, "{{", "}}", |name| {
        super::plain(name.strip_prefix("_.").unwrap_or(name))
    });
    let tag = out.contains("{%");
    (out, computed || tag)
}
