//! A portable request skeleton. Names, paths, descriptions and arbitrary keys can all contain secrets.
use super::Collection;
use serde_json::{Value, json};
use std::collections::HashMap;

const SCHEMA: &str = "https://schema.getpostman.com/json/collection/v2.1.0/collection.json";

pub(super) fn postman(collection: &Collection) -> Result<Value, &'static str> {
    let mut roots = Vec::new();
    let mut folders = HashMap::new();
    for (index, request) in collection.requests.iter().enumerate() {
        let n = index + 1;
        let method = request.method.as_str();
        if !matches!(
            method,
            "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "TRACE" | "CONNECT"
        ) {
            return Err("Only standard HTTP methods can be exported safely.");
        }
        let mut url = format!("{{{{baseUrl}}}}/{{{{route{n}}}}}");
        if let Some((_, query)) = request
            .url
            .split('#')
            .next()
            .unwrap_or_default()
            .split_once('?')
        {
            for (i, _) in query.split('&').filter(|pair| !pair.is_empty()).enumerate() {
                url.push(if i == 0 { '?' } else { '&' });
                url.push_str(&format!("param{i}={{{{query{n}_{i}}}}}"));
            }
        }
        let mut row = json!({"method":method,"url":url});
        let mut headers = Vec::new();
        for (i, pair) in request.headers.iter().enumerate() {
            let key = match pair.key.to_ascii_lowercase().as_str() {
                "authorization" => "Authorization".to_owned(),
                "content-type" => "Content-Type".to_owned(),
                "accept" => "Accept".to_owned(),
                _ => format!("X-Header-{i}"),
            };
            headers
                .push(json!({"key":key,"disabled":true,"value":format!("{{{{header{n}_{i}}}}}")}));
        }
        row["header"] = Value::Array(headers);
        if !request.body.is_empty() {
            row["body"] = json!({"mode":"raw","raw":format!("{{{{body{n}}}}}")});
        }
        let item = json!({"name":format!("{method} request {n}"),"request":row});
        if request.folder.is_empty() {
            roots.push(item);
        } else {
            let slot = folders.entry(&request.folder).or_insert_with(|| {
                roots.push(json!({"name":format!("Group {}", roots.len()+1),"item":[]}));
                roots.len() - 1
            });
            roots[*slot]["item"]
                .as_array_mut()
                .expect("folder items")
                .push(item);
        }
    }
    Ok(json!({"info":{"name":"API templates","schema":SCHEMA,
        "description":"Restore names, baseUrl, routes, query keys and bodies locally. Relink credentials and review disabled headers before sending. No scripts or examples were copied."},
        "item":roots}))
}
