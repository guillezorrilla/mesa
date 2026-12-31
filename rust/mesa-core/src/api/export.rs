//! A portable request skeleton. Names, paths, descriptions and arbitrary keys can all contain secrets.
use super::{Check, Collection, Request};
use serde_json::{Value, json};
use std::collections::HashMap;

const SCHEMA: &str = "https://schema.getpostman.com/json/collection/v2.1.0/collection.json";

// Both formats restore ordinary HTTP templates. Never silently drop a send guard.
pub(super) fn portable(collection: &Collection, allow_capture: bool) -> Result<(), &'static str> {
    check_requests(&collection.requests, allow_capture)
}

fn http_only(requests: &[Request]) -> Result<(), &'static str> {
    if requests.iter().any(|r| r.client.is_some()) {
        return Err(
            "Templates support HTTP requests only. Select collections without protocol clients.",
        );
    }
    Ok(())
}

fn check_requests(requests: &[Request], allow_capture: bool) -> Result<(), &'static str> {
    http_only(requests)?;
    if requests.iter().any(|r| {
        let hooks = &r.runner_hooks;
        // Handoffs omit checks. A failed response must never become eligible for capture.
        let capture_only = r.checks.is_empty()
            && hooks.saves.is_empty()
            && hooks.sets.is_empty()
            && hooks.skips.is_empty()
            && hooks.jumps.is_empty()
            && hooks.captures().all(super::Binding::valid_output)
            && matches!(
                hooks,
                super::RunnerHooks {
                    output: Some(_),
                    input: None,
                    wait_ms: 0,
                    show_status: false,
                    blocked: None,
                    ..
                }
            );
        r.requires_script || !(hooks.empty() || allow_capture && capture_only)
    }) {
        return Err(
            "Unsupported scripts or runner hooks. Only explicitly selected lodash.get captures without response checks can be shared.",
        );
    }
    Ok(())
}

/// A collection for Postman. What it cannot carry is named on its item, and a request that needs it
/// is not sent, there or after an import here, until someone restores it.
pub(super) fn postman(collection: &Collection) -> Result<Value, &'static str> {
    http_only(&collection.requests)?;
    let mut document = templates(&collection.requests, true)?;
    document["info"]["description"] = json!(
        "Restore names, baseUrl, routes, query keys and bodies locally. Relink credentials and review disabled headers before sending. Status and time checks became tests. Each item names what else was left out. No scripts or examples were copied."
    );
    Ok(document)
}

const GUARD: &str = "throw new Error('Mesa left out scripts or run rules this request needs. Restore them, then delete this line.');";

/// Numbers alone are carried, as a text to compare with could be private.
fn carried(request: &Request, item: &mut Value) {
    let mut lines = vec![];
    let mut left = 0;
    for check in &request.checks {
        let claim = match check {
            Check::Status(code) => format!("pm.response.to.have.status({code});"),
            Check::WithinMs(ms @ 1..=65535) => {
                format!("pm.expect(pm.response.responseTime).to.be.at.most({ms});")
            }
            _ => {
                left += 1;
                continue;
            }
        };
        lines.push(format!(
            "pm.test('Check {}', () => {{ {claim} }});",
            lines.len() + 1
        ));
    }
    let hooks = &request.runner_hooks;
    let needed = request.requires_script || !hooks.empty();
    let mut events = vec![];
    if needed {
        events.push(("prerequest", vec![GUARD.to_owned()]));
    }
    if !lines.is_empty() {
        events.push(("test", lines));
    }
    if !events.is_empty() {
        let event = |(listen, exec)| json!({"listen":listen,"script":{"type":"text/javascript","exec":exec}});
        item["event"] = events.into_iter().map(event).collect();
    }
    let captures = hooks.captures().count();
    let mut rest = hooks.clone();
    rest.output = None;
    rest.saves.clear();
    let rules = request.requires_script || !rest.empty();
    let named = [
        (left > 0).then(|| format!("checks ({left})")),
        (captures > 0).then(|| format!("captures ({captures})")),
        rules.then(|| "scripts or run rules".to_owned()),
    ];
    let named: Vec<String> = named.into_iter().flatten().collect();
    if !named.is_empty() {
        item["request"]["description"] = json!(format!("Not copied: {}.", named.join(", ")));
    }
}

pub(crate) fn request_template(mut request: Request, paths: bool) -> Result<Value, &'static str> {
    request.folder.clear();
    let requests = std::slice::from_ref(&request);
    check_requests(requests, false)?;
    let mut template = templates(requests, false)?;
    if paths {
        template["item"][0]["request"]["url"] = json!(super::sharing::request_route(&request)?);
    }
    Ok(template)
}

fn templates(requests: &[Request], carry: bool) -> Result<Value, &'static str> {
    let mut roots = Vec::new();
    let mut folders = HashMap::new();
    for (index, request) in requests.iter().enumerate() {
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
        if !request.body.is_empty()
            || request
                .body_draft
                .as_ref()
                .is_some_and(super::BodyDraft::is_upload)
        {
            row["body"] = json!({"mode":"raw","raw":format!("{{{{body{n}}}}}")});
        }
        let mut item = json!({"name":format!("{method} request {n}"),"request":row});
        if carry {
            carried(request, &mut item);
        }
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
