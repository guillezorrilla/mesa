//! The Rust port of `src/agents/codex/appserver/events.ts`: one JSON-RPC line of `codex app-server`
//! as a typed event, the same object the TS returns. Parsing never fails: a line that is not JSON, or
//! a message Mesa does not know, is an `other` event.

#![forbid(unsafe_code)]

use js_json::{
    Js, is, list, num, num_or_undefined, obj, obj_or_empty, parse, str_or_empty, str_or_undefined,
    string, text,
};
use serde_json::{Map, Value, json};

/// The own properties of `Object.prototype` and the value `DELTAS[key]` finds for each: a function
/// crosses as `{"$function": name}`, the way the recorder writes it; callers only compare it to strings.
fn prototype_value(key: &str) -> Option<Value> {
    let function = match key {
        "__proto__" => return Some(json!({})),
        "constructor" => "Object",
        "__defineGetter__"
        | "__defineSetter__"
        | "hasOwnProperty"
        | "__lookupGetter__"
        | "__lookupSetter__"
        | "isPrototypeOf"
        | "propertyIsEnumerable"
        | "toString" // recorded-literal: an own key of Object.prototype, which DELTAS inherits
        | "valueOf"
        | "toLocaleString" => key,
        _ => return None,
    };
    Some(json!({ "$function": function }))
}

/// A JSON-RPC id as a string; Codex's own ids are numbers.
fn key_of(id: Option<&Js>) -> Value {
    match id {
        Some(Js::Num(n)) => json!(crate::js::number_to_string(*n)),
        id => str_or_empty(id),
    }
}

fn units(v: Option<&Js>) -> &[u16] {
    text(v).unwrap_or_default()
}

/// The text of a list of `{text}` parts, or of strings, the empty ones left out.
fn texts(parts: Option<&Js>, sep: &str) -> Value {
    let sep: Vec<u16> = sep.encode_utf16().collect();
    let pieces: Vec<&[u16]> = list(parts)
        .iter()
        .map(|part| match part {
            Js::Str(s) => s.as_slice(),
            Js::Obj(_) => units(part.get("text")),
            _ => &[],
        })
        .filter(|t| !t.is_empty())
        .collect();
    string(&pieces.join(sep.as_slice()))
}

fn item(raw: Option<&Js>) -> Value {
    let d = obj(raw);
    let field = |key| d.and_then(|d| d.get(key));
    let id = str_or_empty(field("id"));
    let t = field("type");
    if is(t, "userMessage") {
        json!({ "kind": "userMessage", "id": id, "text": texts(field("content"), "\n") })
    } else if is(t, "agentMessage") {
        json!({
            "kind": "agentMessage",
            "id": id,
            "text": str_or_empty(field("text")),
            "phase": str_or_undefined(field("phase")),
        })
    } else if is(t, "plan") {
        // Codex takes a plan out of the message it is in: it reads as one of its own.
        json!({ "kind": "agentMessage", "id": id, "text": str_or_empty(field("text")) })
    } else if is(t, "reasoning") {
        json!({ "kind": "reasoning", "id": id, "text": texts(field("summary"), "\n\n") })
    } else if is(t, "commandExecution") {
        json!({
            "kind": "commandExecution",
            "id": id,
            "command": str_or_empty(field("command")),
            "status": str_or_empty(field("status")),
            "output": str_or_empty(field("aggregatedOutput")),
            "exitCode": num_or_undefined(field("exitCode")),
        })
    } else if is(t, "fileChange") {
        let changes: Vec<Value> = list(field("changes"))
            .iter()
            .filter_map(|c| obj(Some(c)))
            .map(|c| {
                json!({
                    "path": str_or_empty(c.get("path")),
                    "diff": str_or_empty(c.get("diff")),
                    "change": str_or_empty(obj(c.get("kind")).and_then(|k| k.get("type"))),
                })
            })
            .collect();
        json!({ "kind": "fileChange", "id": id, "status": str_or_empty(field("status")), "changes": changes })
    } else if is(t, "mcpToolCall") {
        json!({
            "kind": "mcpToolCall",
            "id": id,
            "server": str_or_empty(field("server")),
            "tool": str_or_empty(field("tool")),
            "status": str_or_empty(field("status")),
            "error": str_or_empty(obj(field("error")).and_then(|e| e.get("message"))),
        })
    } else if is(t, "webSearch") {
        json!({ "kind": "webSearch", "id": id, "query": str_or_empty(field("query")) })
    } else if is(t, "contextCompaction") {
        json!({ "kind": "contextCompaction", "id": id })
    } else {
        json!({ "kind": "other", "id": id, "type": str_or_empty(t) })
    }
}

fn thread(result: Option<&Js>) -> Option<Value> {
    let field = |key| result.and_then(|r| r.get(key));
    let thread_id = units(obj(field("thread")).and_then(|t| t.get("id")));
    if thread_id.is_empty() {
        return None;
    }
    let mut out = Map::new();
    out.insert("type".into(), json!("thread"));
    out.insert("threadId".into(), string(thread_id));
    out.insert("model".into(), str_or_empty(field("model")));
    let policy = units(field("approvalPolicy"));
    if !policy.is_empty() {
        out.insert("approvalPolicy".into(), string(policy));
    }
    let sandbox = units(obj(field("sandbox")).and_then(|s| s.get("type")));
    if !sandbox.is_empty() {
        out.insert("sandbox".into(), string(sandbox));
    }
    Some(Value::Object(out))
}

/// A response to Mesa's request `<method>#<n>`, typed by that method.
fn response(method: &[u16], d: &Js, line: &str) -> Value {
    let error = obj(d.get("error")).map(|e| match text(e.get("message")) {
        Some(m) => string(m),
        None => json!("error"),
    });
    let result = obj(d.get("result"));
    let field = |key| result.and_then(|r| r.get(key));
    let method_is = |m: &str| method.iter().copied().eq(m.encode_utf16());
    if error.is_none() {
        if method_is("thread/start") || method_is("thread/resume") || method_is("thread/fork") {
            if let Some(event) = thread(result) {
                return event;
            }
        } else if method_is("skills/list") {
            let names: Vec<Value> = list(field("data"))
                .iter()
                .filter_map(|entry| obj(Some(entry)))
                .flat_map(|entry| list(entry.get("skills")))
                .filter_map(|s| obj(Some(s)))
                .filter(|s| s.get("enabled") != Some(&Js::Bool(false)))
                .map(|s| units(s.get("name")))
                .filter(|name| !name.is_empty())
                .map(string)
                .collect();
            return json!({ "type": "skills", "names": names });
        } else if method_is("model/list") {
            let models: Vec<Value> = list(field("data"))
                .iter()
                .filter_map(|m| obj(Some(m)))
                .filter(|m| {
                    !units(m.get("id")).is_empty() && m.get("hidden") != Some(&Js::Bool(true))
                })
                .map(|m| {
                    let id = units(m.get("id"));
                    json!({
                        "id": string(id),
                        "name": string(text(m.get("displayName")).unwrap_or(id)),
                        "isDefault": m.get("isDefault") == Some(&Js::Bool(true)),
                    })
                })
                .collect();
            return json!({ "type": "models", "models": models });
        } else if method_is("account/usage/read") {
            return json!({ "type": "usage", "usage": obj_or_empty(result) });
        }
    }
    if method.is_empty() {
        return json!({ "type": "other", "raw": line });
    }
    json!({
        "type": "response",
        "id": str_or_empty(d.get("id")),
        "method": string(method),
        "ok": error.is_none(),
        "error": error.unwrap_or_else(js_json::undefined),
    })
}

/// A server request: an approval Mesa shows as a card, or one it leaves unanswered.
fn server_request(method: &[u16], rpc_id: &Js, p: Option<&Js>) -> Value {
    let field = |key| p.and_then(|p| p.get(key));
    let method_text = String::from_utf16_lossy(method);
    let request_id = key_of(Some(rpc_id));
    if method_text == "item/commandExecution/requestApproval"
        || method_text == "item/fileChange/requestApproval"
    {
        return json!({
            "type": "approval",
            "requestId": request_id,
            "rpcId": rpc_id.to_value(),
            "kind": if method_text.contains("command") { "command" } else { "file" },
            "itemId": str_or_empty(field("itemId")),
            "command": str_or_undefined(field("command")),
            "reason": str_or_undefined(field("reason")),
        });
    }
    json!({ "type": "server_request", "requestId": request_id, "rpcId": rpc_id.to_value(), "method": string(method) })
}

fn notification(method: &[u16], p: Option<&Js>) -> Value {
    let field = |key| p.and_then(|p| p.get(key));
    let turn = obj(field("turn"));
    let turn_field = |key| turn.and_then(|t| t.get(key));
    let method_text = String::from_utf16_lossy(method);
    let kind = match method_text.as_str() {
        "item/agentMessage/delta" | "item/plan/delta" => Some(json!("text")),
        "item/reasoning/summaryTextDelta" => Some(json!("reasoning")),
        "item/commandExecution/outputDelta" => Some(json!("output")),
        key => prototype_value(key),
    };
    if let Some(kind) = kind {
        return json!({
            "type": "delta",
            "kind": kind,
            "itemId": str_or_empty(field("itemId")),
            "text": str_or_empty(field("delta")),
        });
    }
    match method_text.as_str() {
        "turn/started" => {
            json!({ "type": "turn_started", "turnId": str_or_empty(turn_field("id")) })
        }
        "turn/completed" => json!({
            "type": "turn_completed",
            "turnId": str_or_empty(turn_field("id")),
            "status": str_or_empty(turn_field("status")),
            "error": match obj(turn_field("error")) {
                Some(e) => str_or_empty(e.get("message")),
                None => js_json::undefined(),
            },
        }),
        "item/started" => json!({ "type": "item_started", "item": item(field("item")) }),
        "item/completed" => json!({ "type": "item_completed", "item": item(field("item")) }),
        "serverRequest/resolved" => {
            json!({ "type": "resolved", "requestId": key_of(field("requestId")) })
        }
        "account/rateLimits/updated" => {
            json!({ "type": "rate_limits", "rateLimits": obj_or_empty(field("rateLimits")) })
        }
        "thread/tokenUsage/updated" => {
            let usage = obj(field("tokenUsage"));
            let total = obj(usage.and_then(|u| u.get("total")));
            let count = |key| js_json::number(num(total.and_then(|t| t.get(key))).unwrap_or(0.0));
            json!({
                "type": "token_usage",
                "inputTokens": count("inputTokens"),
                "outputTokens": count("outputTokens"),
                "cachedInputTokens": count("cachedInputTokens"),
                "totalTokens": count("totalTokens"),
                "contextWindow": num_or_undefined(usage.and_then(|u| u.get("modelContextWindow"))),
            })
        }
        "error" => json!({
            "type": "error",
            "message": str_or_empty(obj(field("error")).and_then(|e| e.get("message"))),
            "willRetry": field("willRetry") == Some(&Js::Bool(true)),
        }),
        _ => json!({ "type": "notification", "method": string(method) }),
    }
}

/// Port of `requestKey` (`src/agents/codex/appserver/events.ts:93`).
pub fn request_key(id: serde_json::Value) -> Result<serde_json::Value, String> {
    if let Some(n) = crate::js::as_number(&id) {
        return Ok(json!(crate::js::number_to_string(n)));
    }
    Ok(crate::js::string_units(&id).map_or_else(|| json!(""), |u| crate::js::utf16_string(&u)))
}

/// Port of `parseAppServerLine` (`src/agents/codex/appserver/events.ts:282`): one stdout line as an event.
pub fn parse_app_server_line(line: String) -> Result<serde_json::Value, String> {
    let other = || json!({ "type": "other", "raw": line });
    let Some(d @ Js::Obj(_)) = parse(&line) else {
        return Ok(other());
    };
    let method = text(d.get("method")).filter(|m| !m.is_empty());
    let params = obj(d.get("params"));
    Ok(match (method, d.get("id")) {
        (Some(m), Some(id @ (Js::Str(_) | Js::Num(_)))) => server_request(m, id, params),
        (Some(m), _) => notification(m, params),
        (None, Some(id)) => {
            let id = units(Some(id));
            let method = id
                .split(|&u| u == u16::from(b'#'))
                .next()
                .unwrap_or_default();
            response(method, &d, &line)
        }
        (None, None) => other(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_a_response_by_its_method() {
        let line = r#"{"id":"thread/start#1","result":{"thread":{"id":"t"},"model":"m"}}"#;
        let event = parse_app_server_line(line.into()).unwrap();
        assert_eq!(
            event,
            json!({ "type": "thread", "threadId": "t", "model": "m" })
        );
    }

    #[test]
    fn names_a_numeric_request_id() {
        assert_eq!(request_key(json!(7)).unwrap(), json!("7"));
        assert_eq!(request_key(json!(null)).unwrap(), json!(""));
    }
}
