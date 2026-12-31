//! RAML 0.8 and 1.0 in one file. Included files are not read.
mod shared;
mod types;
use super::{EXPANSION_LIMIT, Object, UNSUPPORTED, Value, document, json, text, warn};
use shared::{filled, merge, unfilled};
use types::{entries, example, named, schema};

const DEEPEST: usize = 32;
const PARTS: &str = "Skipped RAML parts of other files, and traits or resource types without their parameters. Review the affected requests.";
const METHODS: [&str; 7] = ["get", "post", "put", "patch", "delete", "head", "options"];

struct Reader<'a> {
    doc: &'a Value,
    /// RAML 1.0 requires a named parameter unless it says otherwise, 0.8 does not.
    strict: bool,
    media: String,
    paths: Object,
    skipped: bool,
    /// What traits, resource types and operations add up to.
    bytes: usize,
}

impl Reader<'_> {
    /// Count what the node takes with its parameters filled in, before that is made.
    fn charge(&mut self, node: &Value, given: &Object) -> Result<(), String> {
        let written = node.to_string();
        let sizes = given.values().map(|value| value.to_string().len());
        let more = written
            .matches("<<")
            .count()
            .saturating_mul(sizes.max().unwrap_or(0));
        self.bytes = self
            .bytes
            .saturating_add(written.len())
            .saturating_add(more);
        if self.bytes > EXPANSION_LIMIT {
            return Err("This definition expands beyond 8 MiB. Split it.".into());
        }
        Ok(())
    }

    /// The named traits or the resource type with their parameters filled in. One of another file,
    /// or with a parameter nobody gave, is left out.
    fn shared(&mut self, node: &Value, list: &str, given: &Object) -> Result<Vec<Value>, String> {
        let one = std::slice::from_ref(node);
        let mut found = vec![];
        for choice in node.as_array().map_or(one, Vec::as_slice) {
            let mut all = given.clone();
            let name = match choice {
                Value::Null => continue,
                Value::Object(named) => named.iter().next().map(|(name, more)| {
                    all.extend(more.as_object().cloned().unwrap_or_default());
                    name.as_str()
                }),
                other => other.as_str(),
            };
            let kept = entries(&self.doc[list])
                .into_iter()
                .find_map(|(key, node)| (Some(key.as_str()) == name).then_some(node));
            match kept.filter(|node| node.is_object()) {
                Some(node) => {
                    self.charge(node, &all)?;
                    found.push(filled(node, &all));
                }
                None => self.skipped = true,
            }
        }
        Ok(found)
    }

    fn parameters(&self, node: &Value, place: &str, out: &mut Vec<Value>) {
        for (key, param) in entries(node) {
            let (name, required) = named(key, param, self.strict || place == "path");
            if place == "header" && name.eq_ignore_ascii_case("content-type") {
                continue;
            }
            out.push(json!({"in":place,"name":name,"required":required,"schema":schema(param, 0)}));
        }
    }

    fn body(&self, node: &Value) -> Option<Value> {
        let typed = entries(node).into_iter().find(|(key, _)| key.contains('/'));
        let (media, node) = match typed {
            Some((media, node)) => (media.as_str(), node),
            None if node.is_null() => return None,
            None => (self.media.as_str(), node),
        };
        let media = if media.ends_with("+json") {
            "application/json"
        } else {
            media
        };
        let mut content = json!({"schema":schema(node, 0)});
        if let Some(example) = example(node) {
            content["example"] = example;
        }
        Some(json!({"content":{media:content}}))
    }

    fn resource(
        &mut self,
        path: &str,
        node: &Value,
        above: &[Value],
        depth: usize,
    ) -> Result<(), String> {
        if depth > DEEPEST {
            return Err("This definition has resources nested too deeply.".into());
        }
        let mut node = node.clone();
        let mut words = path
            .split('/')
            .filter(|part| !part.is_empty() && !part.contains('{'));
        let mut given = Object::new();
        given.insert("resourcePath".into(), json!(path));
        given.insert("resourcePathName".into(), json!(words.next_back()));
        let mut parent = node["type"].clone();
        for _ in 0..DEEPEST {
            for shared in self.shared(&parent.take(), "resourceTypes", &given)? {
                parent = shared["type"].clone();
                merge(&mut node, &shared);
            }
        }
        let mut inherited = above.to_vec();
        self.parameters(&node["uriParameters"], "path", &mut inherited);
        let everywhere = node["is"].clone();
        let mut item = Object::new();
        for (key, method) in entries(&node) {
            let name = key.as_str();
            if !METHODS.contains(&name) {
                continue;
            }
            let mut method = if method.is_null() {
                json!({})
            } else {
                method.clone()
            };
            given.insert("methodName".into(), json!(name));
            for traits in [method["is"].clone(), everywhere.clone()] {
                for shared in self.shared(&traits, "traits", &given)? {
                    merge(&mut method, &shared);
                }
            }
            let mut parameters = inherited.clone();
            self.parameters(&method["queryParameters"], "query", &mut parameters);
            self.parameters(&method["headers"], "header", &mut parameters);
            let responses: Object = entries(&method["responses"])
                .into_iter()
                .map(|(status, _)| (status.clone(), Value::Null))
                .collect();
            self.skipped |= unfilled(&method) || inherited.iter().any(unfilled);
            let mut op = json!({"parameters":parameters,"responses":responses});
            for (from, to) in [("displayName", "summary"), ("description", "description")] {
                if method[from].is_string() {
                    op[to] = method[from].clone();
                }
            }
            if let Some(body) = self.body(&method["body"]) {
                op["requestBody"] = body;
            }
            let secured = [&method["securedBy"], &node["securedBy"]]
                .into_iter()
                .find(|v| !v.is_null());
            if let Some(secured) = secured {
                op["security"] = security(secured);
            }
            self.charge(&op, &Object::new())?;
            item.insert(name.into(), op);
        }
        if !item.is_empty() {
            self.paths.insert(path.into(), Value::Object(item));
        }
        for (key, child) in entries(&node) {
            if key.starts_with('/') {
                let path = format!("{}{key}", path.trim_end_matches('/'));
                self.resource(&path, child, &inherited, depth + 1)?;
            }
        }
        Ok(())
    }
}

/// Each listed scheme is a choice. `null` allows none.
fn security(node: &Value) -> Value {
    let one = std::slice::from_ref(node);
    node.as_array()
        .map_or(one, Vec::as_slice)
        .iter()
        .filter_map(|choice| match choice {
            Value::String(name) => Some(name.clone()),
            other => other.as_object()?.keys().next().cloned(),
        })
        .map(|name| json!({name:[]}))
        .collect()
}

fn scheme(node: &Value) -> Value {
    match text(&node["type"]) {
        "Basic Authentication" => json!({"type":"http","scheme":"basic"}),
        "OAuth 2.0" => json!({"type":"http","scheme":"bearer"}),
        _ => match entries(&node["describedBy"]["headers"]).first() {
            Some((name, _)) => {
                json!({"type":"apiKey","in":"header","name":name.trim_end_matches('?')})
            }
            None => json!({"type":"unsupported"}),
        },
    }
}

/// The file with nothing where another file would go, as its name is no value.
fn without_includes(source: &str) -> String {
    let mut parts = source.split("!include");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let name = part.trim_start_matches([' ', '\t']);
        let end = name.find(|c: char| c.is_whitespace() || ",}]".contains(c));
        out.push_str("null");
        out.push_str(&name[end.unwrap_or(name.len())..]);
    }
    out
}

pub(super) fn read(source: &str, warnings: &mut Vec<String>) -> Result<Value, String> {
    let (doc, _) = document(&without_includes(source))?;
    let doc = &doc;
    if !doc["title"].is_string() {
        return Err(UNSUPPORTED.into());
    }
    let media = match &doc["mediaType"] {
        Value::Array(all) => all.first().map_or("", text),
        one => text(one),
    };
    let mut reader = Reader {
        doc,
        strict: !source.starts_with("#%RAML 0.8"),
        media: if media.is_empty() {
            "application/json"
        } else {
            media
        }
        .into(),
        paths: Object::new(),
        skipped: doc.get("uses").is_some() || source.contains("!include"),
        bytes: 0,
    };
    reader.resource("", &json!(roots(doc)), &[], 0)?;
    let types = doc.get("types").unwrap_or(&doc["schemas"]);
    let schemas: Object = entries(types)
        .into_iter()
        .map(|(name, node)| (name.clone(), schema(node, 0)))
        .collect();
    let schemes: Object = entries(&doc["securitySchemes"])
        .into_iter()
        .map(|(name, node)| (name.clone(), scheme(node)))
        .collect();
    if reader.skipped {
        warn(warnings, PARTS);
    }
    let version = match &doc["version"] {
        Value::String(text) => text.chars().take(64).collect(),
        other => other.to_string(),
    };
    let base = text(&doc["baseUri"]).replace("{version}", &version);
    let mut out = json!({
        "openapi":"3.0.0","info":{"title":doc["title"],"description":doc["description"]},
        "servers":[{"url":base}],"paths":reader.paths,
        "components":{"schemas":schemas,"securitySchemes":schemes},
    });
    if !doc["securedBy"].is_null() {
        out["security"] = security(&doc["securedBy"]);
    }
    Ok(out)
}

/// The resources at the root, without what else stands beside them.
fn roots(doc: &Value) -> Object {
    let fields = doc.as_object().into_iter().flatten();
    fields
        .filter(|(key, _)| key.starts_with('/'))
        .map(|(key, node)| (key.clone(), node.clone()))
        .collect()
}
