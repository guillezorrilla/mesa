//! What a reply proposes: a correction of the draft request, or a fix task for the backend.
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Reply, Request};
use crate::api::{Pair, model::token, store::sensitive};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Change {
    r#in: Part,
    at: String,
    #[serde(default)]
    value: Value,
    #[serde(default)]
    remove: bool,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Part {
    Body,
    Query,
    Header,
}

/// The reply's last closed block fenced as `kind`.
fn block(reply: &str, kind: &str) -> Option<String> {
    let mut found = None;
    let mut open: Option<Vec<&str>> = None;
    for line in reply.lines() {
        let fence = line.trim().strip_prefix("```");
        match (&mut open, fence) {
            (Some(lines), Some("")) => {
                found = Some(lines.join("\n"));
                open = None;
            }
            (Some(lines), _) => lines.push(line),
            (None, Some(name)) if name.trim() == kind => open = Some(Vec::new()),
            _ => {}
        }
    }
    found.filter(|text| !text.trim().is_empty())
}

/// `stale`: the project's code moved since the question, so nothing is offered.
pub fn read(reply: &Reply, stale: bool) -> Result<Value, String> {
    if stale {
        return Ok(json!({"kind": "stale"}));
    }
    if let (Some(text), Some(request)) = (block(&reply.reply, "mesa-request"), &reply.request) {
        let changes: Vec<Change> = serde_json::from_str(&text)
            .map_err(|_| "The reply's request correction could not be read. Ask for it again.")?;
        if changes.is_empty() || changes.len() > 20 {
            return Err("A correction holds 1 to 20 changes. Ask for a smaller one.".into());
        }
        let mut next = request.clone();
        let mut rows = Vec::new();
        for change in &changes {
            let (part, before) = apply(&mut next, change)?;
            let after = (!change.remove).then(|| shown(&change.value));
            rows.push(json!({"in": part, "at": change.at, "before": before, "after": after}));
        }
        return Ok(json!({"kind": "request", "changes": rows, "request": next}));
    }
    Ok(match block(&reply.reply, "mesa-fix") {
        Some(task) => json!({"kind": "fix", "task": task.trim()}),
        None => json!({"kind": "none"}),
    })
}

fn shown(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

fn apply(request: &mut Request, change: &Change) -> Result<(&'static str, Option<String>), String> {
    let name = change.at.rsplit('/').next().unwrap_or_default();
    if sensitive(name) {
        return Err("The correction sets a credential. Change that field yourself.".into());
    }
    let value = shown(&change.value);
    match change.r#in {
        Part::Body => Ok(("body", in_body(request, change)?)),
        Part::Query => Ok(("query", in_query(request, change, &value))),
        Part::Header => {
            if !token(&change.at) || value.chars().any(char::is_control) {
                return Err("The correction holds an invalid header.".into());
            }
            let at = request
                .headers
                .iter()
                .position(|row| row.enabled && row.key.eq_ignore_ascii_case(&change.at));
            let before = at.map(|at| request.headers[at].value.clone());
            match at {
                Some(at) if change.remove => {
                    request.headers.remove(at);
                }
                Some(at) => request.headers[at].value = value,
                None if change.remove => {}
                None => request.headers.push(Pair {
                    key: change.at.clone(),
                    value,
                    enabled: true,
                    description: String::new(),
                }),
            }
            Ok(("header", before))
        }
    }
}

fn in_body(request: &mut Request, change: &Change) -> Result<Option<String>, String> {
    if request
        .body_draft
        .as_ref()
        .is_some_and(|draft| !matches!(draft.mode, crate::api::Mode::Raw))
    {
        return Err("Apply this change in the body editor to preserve the draft format.".into());
    }
    let missing = "The correction names a body field this request does not have room for.";
    let mut body: Value = match request.body.trim() {
        "" => json!({}),
        text => serde_json::from_str(text)
            .map_err(|_| "The request body is not JSON, so correct it by hand.")?,
    };
    let (parent, name) = change.at.rsplit_once('/').ok_or(missing)?;
    let name = name.replace("~1", "/").replace("~0", "~");
    let before = match body.pointer_mut(parent).ok_or(missing)? {
        Value::Object(fields) if change.remove => fields.shift_remove(&name),
        Value::Object(fields) => fields.insert(name, change.value.clone()),
        Value::Array(items) => {
            let at = if name == "-" {
                items.len()
            } else {
                name.parse().map_err(|_| missing)?
            };
            match at {
                at if at < items.len() && change.remove => Some(items.remove(at)),
                at if at < items.len() => {
                    Some(std::mem::replace(&mut items[at], change.value.clone()))
                }
                at if at == items.len() && !change.remove => {
                    items.push(change.value.clone());
                    None
                }
                _ => return Err(missing.into()),
            }
        }
        _ => return Err(missing.into()),
    };
    request.body = format!("{body:#}");
    Ok(before.as_ref().map(shown))
}

fn in_query(request: &mut Request, change: &Change, value: &str) -> Option<String> {
    let encoded =
        |text: &str| url::form_urlencoded::byte_serialize(text.as_bytes()).collect::<String>();
    let (rest, hash) = match request.url.split_once('#') {
        Some((rest, hash)) => (rest.to_owned(), format!("#{hash}")),
        None => (request.url.clone(), String::new()),
    };
    let (base, query) = rest.split_once('?').unwrap_or((&rest, ""));
    let pair = format!("{}={}", encoded(&change.at), encoded(value));
    let mut before = None;
    let mut parts = Vec::new();
    // The other parameters keep their exact text, variables included.
    for part in query.split('&').filter(|part| !part.is_empty()) {
        match url::form_urlencoded::parse(part.as_bytes()).next() {
            Some((key, old)) if key == change.at.as_str() => {
                if before.is_none() && !change.remove {
                    parts.push(pair.clone());
                }
                before.get_or_insert(old.into_owned());
            }
            _ => parts.push(part.to_owned()),
        }
    }
    if before.is_none() && !change.remove {
        parts.push(pair);
    }
    let mark = if parts.is_empty() { "" } else { "?" };
    request.url = format!("{base}{mark}{}{hash}", parts.join("&"));
    before
}
