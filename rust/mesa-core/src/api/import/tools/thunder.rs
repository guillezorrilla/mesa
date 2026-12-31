//! Thunder Client collections and environments.
use super::{Found, Read, Value, collection, json, raw_body, row, script, sign_in, text};
use std::collections::HashMap;

pub(super) fn read(doc: &Value) -> Option<Read> {
    if doc["client"] != "Thunder Client" && doc["clientName"] != "Thunder Client" {
        return None;
    }
    let mut found = Found::default();
    if let Some(variables) = doc["variables"].as_array() {
        let name = ["environmentName", "envName", "name"]
            .into_iter()
            .find_map(|key| doc[key].as_str());
        found
            .environments
            .push(json!({"id":doc["_id"],"name":name,"values":pairs(variables)}));
        return Some(Ok(found));
    }
    let requests = doc["requests"].as_array()?;
    let mut below = HashMap::<&str, Vec<(&Value, bool)>>::new();
    let folders = doc["folders"].as_array().into_iter().flatten();
    for (node, folder) in folders
        .map(|f| (f, true))
        .chain(requests.iter().map(|r| (r, false)))
    {
        below
            .entry(text(&node["containerId"]))
            .or_default()
            .push((node, folder));
    }
    let settings = &doc["settings"];
    let above = rows(&settings["headers"]);
    let base = text(&settings["options"]["baseUrl"]);
    let mut items = items("", 0, &mut below, &above, base, &mut found);
    // A folder that is not in the file still has its requests.
    let mut lost: Vec<&str> = below.keys().copied().collect();
    lost.sort_unstable();
    for id in lost {
        items.extend(self::items(id, 0, &mut below, &above, base, &mut found));
    }
    let name = text(&doc["collectionName"]);
    let mut root = collection(text(&doc["_id"]), name, "", vec![], items);
    root["event"] = events(settings);
    if let Some(auth) = auth(&settings["auth"]) {
        root["auth"] = auth;
    }
    found.collections.push(root);
    Some(Ok(found))
}

fn items<'a>(
    id: &str,
    level: usize,
    below: &mut HashMap<&'a str, Vec<(&'a Value, bool)>>,
    above: &[Value],
    base: &str,
    found: &mut Found,
) -> Vec<Value> {
    if level > super::DEEPEST {
        found.over = Some(super::DEEP.into());
        return vec![];
    }
    // Taking each list once also ends a loop of parents.
    let mut nodes = below.remove(id).unwrap_or_default();
    nodes.sort_by(|a, b| {
        let key = |node: &Value| node["sortNum"].as_f64().unwrap_or_default();
        key(a.0).total_cmp(&key(b.0))
    });
    let mut out = vec![];
    for (node, folder) in nodes {
        let settings = if folder { &node["settings"] } else { node };
        let headers = super::headers(above, &rows(&settings["headers"]));
        let auth = auth(&settings["auth"]);
        let mut item = json!({"name":node["name"],"event":events(settings)});
        if folder {
            let base = settings["options"]["baseUrl"].as_str().unwrap_or(base);
            item["item"] =
                items(text(&node["_id"]), level + 1, below, &headers, base, found).into();
            if let Some(auth) = auth {
                item["auth"] = auth;
            }
            out.push(item);
            continue;
        }
        let url = text(&node["url"]);
        let url = if url.starts_with('/') {
            format!("{base}{url}")
        } else {
            url.into()
        };
        if !super::fits(found, &url, &headers) {
            break;
        }
        item["id"] = node["_id"].clone();
        item["request"] = request(node, url, headers);
        if let Some(auth) = auth {
            item["request"]["auth"] = auth;
        }
        super::finish(&mut item, &[], &template);
        out.push(item);
    }
    out
}

fn request(node: &Value, mut url: String, headers: Vec<Value>) -> Value {
    let (paths, query): (Vec<_>, Vec<_>) = node["params"]
        .as_array()
        .into_iter()
        .flatten()
        .partition(|row| row["isPath"] == true);
    for path in &paths {
        // Thunder writes {id} in a path. Two braces are a variable there too.
        let name = text(&path["name"]);
        url = url.replace(&format!("/{{{name}}}"), &format!("/:{name}"));
    }
    // The URL text usually repeats the rows, so the rows win.
    let query = pairs(query);
    let bare = if query.is_empty() {
        url.as_str()
    } else {
        url.split('?').next().unwrap_or_default()
    };
    let mut address = json!({"raw":bare,"query":query});
    address["variable"] = pairs(paths).into();
    json!({"method":node["method"],"header":headers,"url":address,
        "description":node["docs"],"body":body(&node["body"])})
}

fn pairs<'a>(rows: impl IntoIterator<Item = &'a Value>) -> Vec<Value> {
    rows.into_iter()
        .filter(|pair| !text(&pair["name"]).trim().is_empty())
        .map(|pair| {
            row(
                text(&pair["name"]),
                text(&pair["value"]),
                pair["isDisabled"] != true,
            )
        })
        .collect()
}

fn rows(value: &Value) -> Vec<Value> {
    pairs(value.as_array().into_iter().flatten())
}

fn body(body: &Value) -> Value {
    match text(&body["type"]) {
        "formencoded" => json!({"mode":"urlencoded","urlencoded":rows(&body["form"])}),
        "formdata" => {
            let mut parts = rows(&body["form"]);
            parts.extend(rows(&body["files"]).into_iter().map(|mut file| {
                file["type"] = json!("file");
                file["src"] = file["value"].take();
                file
            }));
            json!({"mode":"formdata","formdata":parts})
        }
        "graphql" => json!({"mode":"graphql","graphql":body["graphql"]}),
        "binary" => json!({"mode":"file","file":{"src":body["binary"]}}),
        "" | "none" => Value::Null,
        kind => raw_body(text(&body["raw"]), kind),
    }
}

/// None inherits from the folder or the collection.
fn auth(auth: &Value) -> Option<Value> {
    Some(match auth["type"].as_str()? {
        "inherit" => return None,
        "none" => json!({"type":"noauth"}),
        "bearer" => sign_in("bearer", json!({"token":auth["bearer"]})),
        "basic" => sign_in("basic", json!({})),
        "ntlm" => sign_in("ntlm", json!({})),
        "aws" => sign_in("awsv4", json!({})),
        "oauth2" => sign_in("oauth2", json!({})),
        _ => sign_in("unsupported", json!({})),
    })
}

fn events(node: &Value) -> Value {
    let mut events = vec![];
    for test in node["tests"].as_array().into_iter().flatten() {
        let code = super::status_code(text(&test["value"]));
        events.push(match (text(&test["type"]), text(&test["action"]), code) {
            ("res-code", "equal", Some(code)) => super::status_test(code),
            (kind, action, _) => script("test", &format!("Thunder Client test {kind} {action}")),
        });
    }
    let scripts = ["preReq", "postReq"].map(|key| &node[key]);
    for (stage, steps) in ["prerequest", "test"].into_iter().zip(scripts) {
        if steps.as_object().is_some_and(|steps| {
            steps
                .values()
                .any(|v| !matches!(v, Value::Null) && v.as_array().is_none_or(|v| !v.is_empty()))
        }) {
            events.push(script(stage, "Thunder Client runs other steps here."));
        }
    }
    events.into()
}

/// `{{name}}` is the same in both. Filters and system variables need Thunder Client.
fn template(text: &str) -> (String, bool) {
    super::variables(text, "{{", "}}", super::plain)
}
