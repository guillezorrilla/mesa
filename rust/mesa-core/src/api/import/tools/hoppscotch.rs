//! Hoppscotch collections and environments, one or a list.
use super::{Found, Read, Value, collection, json, raw_body, row, script, sign_in, text};

fn is_collection(doc: &Value) -> bool {
    // Postman v1 also has folders and requests, and no version.
    !doc["v"].is_null() && doc["folders"].is_array() && doc["requests"].is_array()
}

fn is_environment(doc: &Value) -> bool {
    doc["name"].is_string()
        && doc["variables"].as_array().is_some_and(|rows| {
            rows.iter().all(|row| row["key"].is_string())
                && (!doc["v"].is_null() || rows.iter().any(|row| row["secret"].is_boolean()))
        })
}

pub(super) fn read(doc: &Value) -> Option<Read> {
    let docs = doc
        .as_array()
        .map_or(std::slice::from_ref(doc), Vec::as_slice);
    let mut found = Found::default();
    if docs.is_empty() {
        return None;
    }
    if docs.iter().all(is_collection) {
        for doc in docs {
            let (mut root, variables) =
                (folder(doc, &[], &mut found), variables(&doc["variables"]));
            let items = root["item"]
                .as_array_mut()
                .map(std::mem::take)
                .unwrap_or_default();
            let id = ["_ref_id", "id"]
                .into_iter()
                .find_map(|key| doc[key].as_str());
            let mut done = collection(
                id.unwrap_or_default(),
                text(&doc["name"]),
                text(&doc["description"]),
                variables,
                items,
            );
            done["event"] = root["event"].take();
            if root["auth"].is_object() {
                done["auth"] = root["auth"].take();
            }
            found.collections.push(done);
        }
    } else if docs.iter().all(is_environment) {
        for doc in docs {
            found.environments.push(
                json!({"id":doc["id"],"name":doc["name"],"values":variables(&doc["variables"])}),
            );
        }
    } else {
        return None;
    }
    Some(Ok(found))
}

fn variables(rows: &Value) -> Vec<Value> {
    let rows = rows.as_array().into_iter().flatten();
    rows.map(|pair| {
        let value = ["currentValue", "value", "initialValue"]
            .into_iter()
            .map(|key| text(&pair[key]))
            .find(|value| !value.is_empty())
            .unwrap_or_default();
        let mut found = row(text(&pair["key"]), &template(value).0, true);
        if pair["secret"] == true {
            found["type"] = json!("secret");
        }
        found
    })
    .collect()
}

fn folder(node: &Value, above: &[Value], found: &mut Found) -> Value {
    let headers = super::headers(above, &rows(&node["headers"]));
    let mut items = vec![];
    for child in node["folders"].as_array().into_iter().flatten() {
        found.omit(
            "Folder variables",
            child["variables"].as_array().map_or(0, Vec::len),
        );
        items.push(folder(child, &headers, found));
    }
    for source in node["requests"].as_array().into_iter().flatten() {
        let graphql = source["query"].is_string();
        let url = text(&source[if graphql { "url" } else { "endpoint" }]);
        let headers = super::headers(&headers, &rows(&source["headers"]));
        if !super::fits(found, url, &headers) {
            break;
        }
        found.omit(
            "Saved examples",
            source["responses"]
                .as_object()
                .map_or(0, |saved| saved.len()),
        );
        // These belong to one request. Mesa writes them where they are used.
        let own: Vec<Value> = variables(&source["requestVariables"])
            .into_iter()
            .zip(source["requestVariables"].as_array().into_iter().flatten())
            .filter(|(_, source)| source["active"] != false)
            .map(|(row, _)| row)
            .collect();
        let method = if graphql {
            json!("POST")
        } else {
            source["method"].clone()
        };
        let body = if graphql {
            json!({"mode":"graphql","graphql":{"query":source["query"],"variables":source["variables"]}})
        } else {
            body(&source["body"])
        };
        let mut request = json!({"method":method,"header":headers,"body":body,
            "url":json!({"raw":url,"query":rows(&source["params"])}),"description":source["description"]});
        if let Some(auth) = auth(&source["auth"]) {
            request["auth"] = auth;
        }
        let mut item = json!({"id":source["_ref_id"].as_str().or(source["id"].as_str()),
            "name":source["name"],"event":events(source),"request":request});
        super::finish(&mut item, &own, &template);
        items.push(item);
    }
    let mut folder = json!({"name":node["name"],"event":events(node),"item":items});
    if let Some(auth) = auth(&node["auth"]) {
        folder["auth"] = auth;
    }
    folder
}

fn events(node: &Value) -> Value {
    [("prerequest", "preRequestScript"), ("test", "testScript")]
        .into_iter()
        // The tool saves this line in every new request.
        .map(|(stage, key)| {
            (
                stage,
                text(&node[key])
                    .trim()
                    .trim_start_matches("export {};")
                    .trim(),
            )
        })
        .filter(|(_, source)| !source.is_empty())
        .map(|(stage, source)| script(stage, source))
        .collect()
}

fn rows(value: &Value) -> Vec<Value> {
    let rows = value.as_array().into_iter().flatten();
    rows.filter(|pair| !text(&pair["key"]).trim().is_empty())
        .map(|pair| {
            let mut found = row(
                text(&pair["key"]),
                text(&pair["value"]),
                pair["active"] != false,
            );
            found["description"] = pair["description"].clone();
            if pair["isFile"] == true {
                found["type"] = json!("file");
            }
            found
        })
        .collect()
}

fn body(body: &Value) -> Value {
    match text(&body["contentType"]) {
        "" => Value::Null,
        "multipart/form-data" => json!({"mode":"formdata","formdata":rows(&body["body"])}),
        "application/x-www-form-urlencoded" => {
            // One `key: value` a line. A row that is off starts with #.
            let lines = text(&body["body"])
                .lines()
                .filter(|line| !line.trim().is_empty());
            let rows: Vec<Value> = lines
                .map(|line| {
                    let on = line.trim_start().strip_prefix('#');
                    let (key, value) = on.unwrap_or(line).split_once(':').unwrap_or((line, ""));
                    row(key.trim(), value.trim(), on.is_none())
                })
                .collect();
            json!({"mode":"urlencoded","urlencoded":rows})
        }
        "application/octet-stream" => json!({"mode":"file","file":{}}),
        media => raw_body(text(&body["body"]), media),
    }
}

/// None inherits from the folder.
fn auth(auth: &Value) -> Option<Value> {
    let kind = auth["authType"].as_str()?;
    if kind == "inherit" {
        return None;
    }
    if auth["authActive"] == false {
        return Some(json!({"type":"noauth"}));
    }
    Some(match kind {
        "none" => json!({"type":"noauth"}),
        "bearer" => sign_in("bearer", json!({"token":template(text(&auth["token"])).0})),
        "api-key" if auth["addTo"] == "HEADERS" => sign_in(
            "apikey",
            json!({"key":auth["key"],"value":template(text(&auth["value"])).0,"in":"header"}),
        ),
        "basic" | "digest" => sign_in(kind, json!({})),
        "aws-signature" => sign_in(
            "awsv4",
            json!({"addAuthDataToQuery":auth["addTo"] == "QUERY_PARAMS"}),
        ),
        "hawk" => sign_in("hawk", json!({"algorithm":auth["algorithm"]})),
        "akamai-eg" => sign_in("edgegrid", json!({})),
        "oauth-2" if auth["addTo"] != "QUERY_PARAMS" => sign_in("oauth2", json!({})),
        _ => sign_in("unsupported", json!({})),
    })
}

/// `<<name>>` as `{{name}}`.
fn template(text: &str) -> (String, bool) {
    super::variables(text, "<<", ">>", super::plain)
}
