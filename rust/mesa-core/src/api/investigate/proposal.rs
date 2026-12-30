//! What a reply proposes: a correction of the draft request, or a fix task for the backend.
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Reply, Request};
use crate::api::{Pair, checks::private, model::token, store::credential_header};

const CREDENTIAL: &str = "The correction touches a credential. Change that field yourself.";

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
        let invalid = "The reply's request correction could not be read. Ask for it again.";
        let changes: Vec<Change> =
            serde_json::from_value(lossless(&text, invalid)?).map_err(|_| invalid)?;
        if changes.is_empty() || changes.len() > 20 {
            return Err("A correction holds 1 to 20 changes. Ask for a smaller one.".into());
        }
        let mut next = request.clone();
        let mut rows = Vec::new();
        for change in &changes {
            let (part, before) = apply(&mut next, change)?;
            let after = (!change.remove).then(|| shown(change));
            rows.push(json!({"in": part, "at": change.at, "before": before, "after": after}));
        }
        return Ok(json!({"kind": "request", "changes": rows, "request": next}));
    }
    Ok(match block(&reply.reply, "mesa-fix") {
        Some(task) => json!({"kind": "fix", "task": task.trim()}),
        None => json!({"kind": "none"}),
    })
}

// A Value can drop duplicate members or round a large number. Refuse any rewrite that
// changes tokens outside the proposed edit, even if the resulting JSON still parses.
fn lossless(text: &str, invalid: &str) -> Result<Value, String> {
    let value: Value = serde_json::from_str(text).map_err(|_| invalid)?;
    let mut quoted = false;
    let mut escaped = false;
    let compact = text.bytes().filter(|&byte| {
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            quoted = !quoted;
        }
        quoted || !byte.is_ascii_whitespace()
    });
    if !compact.eq(value.to_string().bytes()) {
        return Err(
            "This JSON cannot be rewritten without changing other tokens. Correct it by hand."
                .into(),
        );
    }
    Ok(value)
}

fn shown(change: &Change) -> String {
    match (&change.r#in, &change.value) {
        (Part::Header | Part::Query, Value::String(text)) => text.clone(),
        (_, value) => value.to_string(),
    }
}

fn apply(request: &mut Request, change: &Change) -> Result<(&'static str, Option<String>), String> {
    if private(&change.at, &change.value) {
        return Err(CREDENTIAL.into());
    }
    let value = shown(change);
    match change.r#in {
        Part::Body => Ok(("body", in_body(request, change)?)),
        Part::Query => Ok(("query", in_query(request, change, &value)?)),
        Part::Header => {
            if !token(&change.at) || value.chars().any(char::is_control) {
                return Err("The correction holds an invalid header.".into());
            }
            if request.headers.iter().any(|row| {
                row.key.eq_ignore_ascii_case(&change.at)
                    && (credential_header(&row.key, &row.description)
                        || private("", &Value::String(row.value.clone())))
            }) {
                return Err(CREDENTIAL.into());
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
        text => lossless(text, "The request body is not JSON, so correct it by hand.")?,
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
    if before.as_ref().is_some_and(|old| private("", old)) {
        return Err(CREDENTIAL.into());
    }
    request.body = format!("{body:#}");
    Ok(before.map(|value| value.to_string()))
}

fn in_query(request: &mut Request, change: &Change, value: &str) -> Result<Option<String>, String> {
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
    for part in query.split('&').filter(|_| !query.is_empty()) {
        match url::form_urlencoded::parse(part.as_bytes()).next() {
            Some((key, old)) if key == change.at.as_str() => {
                if before.is_some() {
                    return Err(
                        "This query parameter occurs more than once. Edit it in Params.".into(),
                    );
                }
                if private("", &Value::String(old.to_string())) {
                    return Err(CREDENTIAL.into());
                }
                if !change.remove {
                    parts.push(pair.clone());
                }
                before = Some(old.into_owned());
            }
            _ => parts.push(part.to_owned()),
        }
    }
    if before.is_none() {
        if change.remove {
            return Ok(None);
        }
        parts.push(pair);
    }
    let mark = if parts.is_empty() { "" } else { "?" };
    request.url = format!("{base}{mark}{}{hash}", parts.join("&"));
    Ok(before)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn propose(body: &str, query: &str, changes: Value) -> Result<Value, String> {
        let request = serde_json::from_value(json!({
            "id":"r","name":"Add","folder":"","method":"POST","description":"",
            "url":format!("https://shop.invalid/items?{query}#section"),
            "headers":[{"key":"X-Account","value":"canary","enabled":true,
                "description":"API key authorization"}],
            "body":body,"settings":crate::api::Settings::default()
        }))
        .unwrap();
        let reply = format!("```mesa-request\n{changes}\n```");
        read(
            &Reply {
                reply,
                request: Some(request),
            },
            false,
        )
    }

    #[test]
    fn refuses_credential_ancestors_subtrees_and_custom_auth_headers() {
        let body =
            r#"{"account":{"nested":[{"password":"canary"}]},"credentials":{"value":"canary"}}"#;
        for change in [
            json!({"in":"body","at":"/account","remove":true}),
            json!({"in":"body","at":"/credentials/value","value":"other"}),
            json!({"in":"body","at":"/new","value":[{"password":"other"}]}),
            json!({"in":"header","at":"x-account","value":"other"}),
            json!({"in":"query","at":"api_key","remove":true}),
        ] {
            assert_eq!(propose(body, "", json!([change])).unwrap_err(), CREDENTIAL);
        }
    }

    #[test]
    fn refuses_lossy_json_and_ambiguous_query_edits() {
        for body in [
            r#"{"quantity":0,"id":1,"id":2}"#,
            r#"{"quantity":0,"id":123456789012345678901234567890}"#,
        ] {
            let changes = json!([{"in":"body","at":"/quantity","value":1}]);
            assert!(propose(body, "", changes).is_err());
        }
        for change in [
            json!({"in":"query","at":"tag","value":"green"}),
            json!({"in":"query","at":"tag","remove":true}),
        ] {
            assert!(propose("{}", "tag=blue&t%61g=red", json!([change])).is_err());
        }
    }

    #[test]
    fn shows_json_types_and_preserves_unrelated_query_text() {
        let proposal = propose(
            r#"{ "quantity": "1", "note": "a b" }"#,
            "tag=blue&&tag=red&limit=5",
            json!([
                {"in":"body","at":"/quantity","value":1},
                {"in":"body","at":"/note","value":"true"},
                {"in":"query","at":"limit","value":"10"},
                {"in":"header","at":"X-Mode","value":"plain"}
            ]),
        )
        .unwrap();
        let changes = &proposal["changes"];
        assert_eq!(changes[0]["before"], r#""1""#);
        assert_eq!(changes[0]["after"], "1");
        assert_eq!(changes[1]["after"], r#""true""#);
        assert_eq!(changes[2]["after"], "10");
        assert_eq!(changes[3]["after"], "plain");
        assert_eq!(
            proposal["request"]["url"],
            "https://shop.invalid/items?tag=blue&&tag=red&limit=10#section"
        );
    }
}
