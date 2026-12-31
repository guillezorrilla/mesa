//! AsyncAPI 2 and 3 in one file. Mesa takes the other side of each operation: it sends what the
//! described application receives, and receives what that application sends.
use std::borrow::Cow;

use super::super::{Budget, Collection, Request, address, id};
use super::{Import, Object, Value, json, openapi, text, warn};
use crate::api::protocol::Client;
use crate::api::{Settings, sensitive};

/// How many servers of one operation are looked at.
const SERVERS: usize = 100;

struct Operation<'a> {
    name: String,
    description: String,
    channel: String,
    /// Mesa sends the message.
    sends: bool,
    /// Many operations can share a large one.
    message: &'a Value,
    method: String,
    servers: Vec<Cow<'a, str>>,
}

/// The last name of a reference.
fn target(node: &Value) -> Cow<'_, str> {
    let name = text(&node["$ref"]).rsplit('/').next().unwrap_or_default();
    if name.contains('~') {
        name.replace("~1", "/").replace("~0", "~").into()
    } else {
        name.into()
    }
}

fn first(messages: &Value) -> &Value {
    match messages {
        Value::Array(all) => all.first().unwrap_or(&Value::Null),
        Value::Object(all) if all.contains_key("oneOf") => first(&messages["oneOf"]),
        other => other,
    }
}

/// Version 2: a channel's `publish` is what others may send to it.
fn second(doc: &Value) -> Vec<Operation<'_>> {
    let mut found = vec![];
    for (channel, item) in doc["channels"].as_object().into_iter().flatten() {
        for (kind, sends) in [("publish", true), ("subscribe", false)] {
            let Some(op) = item.get(kind) else { continue };
            let names = item["servers"].as_array().into_iter().flatten();
            found.push(Operation {
                name: [&op["summary"], &op["operationId"]]
                    .into_iter()
                    .find_map(Value::as_str)
                    .map_or_else(|| format!("{kind} {channel}"), str::to_owned),
                description: text(&op["description"]).into(),
                channel: channel.clone(),
                sends,
                message: first(&op["message"]),
                method: text(&op["bindings"]["http"]["method"]).into(),
                servers: names.map(|v| text(v).into()).take(SERVERS).collect(),
            });
        }
    }
    found
}

/// Version 3: the operation says what the application itself does.
fn third(doc: &Value) -> Vec<Operation<'_>> {
    let mut found = vec![];
    for (name, op) in doc["operations"].as_object().into_iter().flatten() {
        let key = target(&op["channel"]);
        let channel = &doc["channels"][&*key];
        let named = op["messages"].get(0).map(target);
        let messages = channel["messages"].as_object();
        let message = named
            .and_then(|name| messages?.get(&*name))
            .or_else(|| messages?.values().next());
        let servers = channel["servers"].as_array().into_iter().flatten();
        found.push(Operation {
            name: op["summary"].as_str().unwrap_or(name).into(),
            description: text(&op["description"]).into(),
            channel: channel["address"].as_str().unwrap_or(&key).into(),
            sends: op["action"] == "receive",
            message: message.unwrap_or(&Value::Null),
            method: text(&op["bindings"]["http"]["method"]).into(),
            servers: servers.map(target).take(SERVERS).collect(),
        });
    }
    found
}

/// The protocol, and the address in the scheme Mesa's client for it takes.
fn server(node: &Value) -> Option<(&'static str, String)> {
    let protocol = text(&node["protocol"]).to_ascii_lowercase();
    let (client, scheme) = match protocol.as_str() {
        "ws" => ("WebSocket", "ws"),
        "wss" => ("WebSocket", "wss"),
        "mqtt" | "mqtt5" => ("MQTT", "mqtt"),
        "mqtts" | "secure-mqtt" => ("MQTT", "mqtts"),
        "kafka" => ("Kafka", "kafka"),
        "kafka-secure" => ("Kafka", "kafkas"),
        "http" => ("HTTP", "http"),
        "https" => ("HTTP", "https"),
        _ => return None,
    };
    let written = node["url"].as_str().unwrap_or_else(|| text(&node["host"]));
    let (before, host) = written.split_once("://").unwrap_or(("", written));
    // An address that asks for TLS keeps it, whatever the protocol says.
    let secure = matches!(before, "https" | "wss" | "mqtts" | "kafkas" | "ssl" | "tls");
    let scheme = match scheme.strip_suffix('s').unwrap_or(scheme) {
        plain if secure => format!("{plain}s"),
        _ => scheme.to_owned(),
    };
    let path = text(&node["pathname"]);
    let mut address = format!("{scheme}://{}{path}", host.trim_end_matches('/'));
    for (name, variable) in node["variables"].as_object().into_iter().flatten() {
        // A default can name another variable, so the address could grow without end.
        if let Some(value) = variable["default"].as_str().filter(|v| v.len() <= 256)
            && address.len() <= 4096
        {
            address = address.replace(&format!("{{{name}}}"), value);
        }
    }
    Some((client, address))
}

/// What Mesa's Kafka check can hold of a payload schema, and whether that is all of it.
fn reduced(schema: &Value, depth: usize) -> Option<(Value, bool)> {
    let fields = schema.as_object().filter(|_| depth < 16)?;
    let kind = schema["type"].as_str()?;
    let mut out = json!({"type":kind});
    let mut whole = true;
    for (key, value) in fields {
        match key.as_str() {
            "required" if value.is_array() => out["required"] = value.clone(),
            "properties" => {
                let mut kept = Object::new();
                for (name, node) in value.as_object()? {
                    let (node, all) = reduced(node, depth + 1)?;
                    whole &= all;
                    kept.insert(name.clone(), node);
                }
                out["properties"] = Value::Object(kept);
            }
            "items" => {
                let (node, all) = reduced(value, depth + 1)?;
                whole &= all;
                out["items"] = node;
            }
            "type" | "description" | "title" | "example" | "examples" => {}
            _ => whole = false,
        }
    }
    Some((out, whole))
}

pub(super) fn read(doc: &Value, preview: &mut Import) -> Result<(), String> {
    let version = text(&doc["asyncapi"]);
    if !version.starts_with("2.") && !version.starts_with("3.") {
        return Err("Expected an AsyncAPI 2 or 3 document.".into());
    }
    let warnings = &mut preview.warnings;
    let operations = if version.starts_with('2') {
        second(doc)
    } else {
        third(doc)
    };
    let servers: Vec<(&String, &Value)> =
        doc["servers"].as_object().into_iter().flatten().collect();
    let mut budget = Budget::default();
    let mut requests = vec![];
    let mut skipped = false;
    for op in operations {
        let listed = |name: &str| op.servers.is_empty() || op.servers.iter().any(|s| s == name);
        let peer = servers
            .iter()
            .filter(|(name, _)| listed(name))
            .find_map(|(_, node)| server(node));
        let Some((kind, base)) = peer else {
            *preview
                .unsupported
                .entry("Channels of other protocols".into())
                .or_default() += 1;
            warn(
                warnings,
                "Skipped AsyncAPI operations without a WebSocket, MQTT, Kafka or HTTP server.",
            );
            continue;
        };
        // A shared message can be large, so it counts before it is copied out.
        let (message, unread) = openapi::followed(doc, op.message);
        skipped |= unread;
        let payload = &message["payload"];
        // Version 3 can wrap the schema with its format.
        let schema = payload
            .get("schema")
            .filter(|_| payload.get("schemaFormat").is_some());
        let schema = schema.unwrap_or(payload);
        budget.request(message.to_string().len() + base.len() + op.channel.len())?;
        let web = matches!(kind, "WebSocket" | "HTTP");
        let url = if web {
            openapi::join(&base, &format!("/{}", op.channel.trim_start_matches('/')))
        } else {
            base
        };
        let url = address(&url.replace('{', "{{").replace('}', "}}"), warnings);
        if url.is_empty() {
            continue;
        }
        let topic = op.channel.replace('{', "{{").replace('}', "}}");
        let mut notes = vec![];
        let client = match kind {
            "WebSocket" => Some(json!({"kind":kind,"expected":""})),
            "MQTT" => Some(json!({"kind":kind,"topic":topic,"expected":""})),
            "Kafka" => {
                let schema = reduced(schema, 0).map(|(schema, whole)| {
                    if !whole {
                        notes.push("The record check keeps only types, required fields, properties and items.");
                    }
                    schema.to_string()
                });
                if schema.is_none() {
                    notes.push("The payload schema is not checked, as it uses more than types, properties and items.");
                }
                let operation = if op.sends { "Produce" } else { "Consume" };
                Some(
                    json!({"kind":kind,"topic":topic,"schema":schema.unwrap_or_default(),
                    "operation":operation,"offset":"0","count":10,"expected":""}),
                )
            }
            _ => None,
        };
        let client = client
            .map(serde_json::from_value::<Client>)
            .transpose()
            .map_err(|_| "Cannot read this AsyncAPI channel.")?;
        let mut body = String::new();
        if op.sends {
            let example = message["examples"].get(0).and_then(|e| e.get("payload"));
            match openapi::invented(example, schema) {
                Some(value) => body = value.to_string(),
                None => notes.push("Write the message to send."),
            }
        } else {
            notes.push("Mesa receives on this channel.");
        }
        let method = if kind == "HTTP" && crate::api::model::token(&op.method) {
            op.method.to_ascii_uppercase()
        } else if kind == "HTTP" && !op.sends {
            "GET".into()
        } else {
            "POST".into()
        };
        let mut headers = vec![];
        if kind == "HTTP" && !body.is_empty() {
            let named = [&message["contentType"], &doc["defaultContentType"]];
            let media = named.into_iter().find_map(Value::as_str);
            let media = media.filter(|m| m.len() <= 100 && !m.chars().any(char::is_control));
            headers.push(openapi::header(
                "Content-Type",
                media.unwrap_or("application/json"),
            ));
        }
        let named = message["headers"]["properties"].as_object();
        let required = message["headers"]["required"].as_array();
        let asked = named.into_iter().flatten().filter(|(name, _)| {
            required.is_some_and(|all| all.iter().any(|v| v == name.as_str())) && !sensitive(name)
        });
        if asked.count() > 0 {
            notes.push("Message headers are not imported.");
        }
        let description = [op.description, notes.join(" ")]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        requests.push(Request {
            id: id()?,
            postman_id: None,
            client,
            name: op.name,
            method,
            folder: String::new(),
            url,
            headers,
            body,
            description,
            settings: Settings::default(),
            auth: None,
            checks: vec![],
            params: vec![],
            examples: vec![],
            body_draft: None,
            requires_script: false,
            runner_hooks: Default::default(),
        });
    }
    if skipped {
        warn(
            warnings,
            "Skipped AsyncAPI references outside this file, or that repeat themselves.",
        );
    }
    if requests.is_empty() {
        return Err("No AsyncAPI operation Mesa has a client for in this definition.".into());
    }
    preview.source_kind = Some("Collection".into());
    preview.collections.push(Collection {
        origin: None,
        id: id()?,
        source: None,
        authorization: Default::default(),
        postman_id: None,
        name: doc["info"]["title"]
            .as_str()
            .unwrap_or("Imported API")
            .into(),
        description: text(&doc["info"]["description"]).into(),
        variables: vec![],
        requests,
    });
    Ok(())
}
