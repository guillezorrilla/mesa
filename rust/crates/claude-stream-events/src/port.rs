//! The Rust port of `src/agents/claude/stream/events.ts`: one line of `claude -p --output-format
//! stream-json` as a typed event, the same object the TS returns. Parsing never fails: a line that is
//! not JSON, or an event Mesa does not know, is an `other` event holding the raw line.

#![forbid(unsafe_code)]

use js_json::{
    Js, is, list, num, num_or_undefined, obj, obj_or_empty, parse, str_or_empty, str_or_undefined,
    string, text, undefined,
};
use serde_json::{Value, json};

/// The own properties of `Object.prototype`: a lookup in an object literal finds them too.
const PROTOTYPE_KEYS: [&str; 12] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

/// `String(v)`, the property key JS reads `DELTA_KINDS[v]` at.
fn property_key(v: Option<&Js>) -> String {
    match v {
        None => "undefined".into(),
        Some(Js::Null) => "null".into(),
        Some(Js::Bool(b)) => b.to_string(),
        Some(Js::Num(n)) => crate::js::number_to_string(*n),
        Some(Js::Str(s)) => String::from_utf16_lossy(s),
        Some(Js::Arr(items)) => items
            .iter()
            .map(|item| match item {
                Js::Null => String::new(),
                item => property_key(Some(item)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Js::Obj(_)) => "[object Object]".into(),
        // INFALLIBLE: the line is JSON.parse's, which makes none of these.
        Some(Js::Undefined | Js::Date(_) | Js::Buffer(_) | Js::Map(_) | Js::Set(_)) => {
            unreachable!()
        }
    }
}

/// `DELTA_KINDS[type]`: the kind Mesa names a delta and the field holding its text. A key of
/// `Object.prototype` is found too, with neither, as in JS.
fn delta_kind(delta_type: Option<&Js>) -> Option<(Value, &'static str)> {
    match property_key(delta_type).as_str() {
        "text_delta" => Some((json!("text"), "text")),
        "thinking_delta" => Some((json!("thinking"), "thinking")),
        "input_json_delta" => Some((json!("input_json"), "partial_json")),
        key if PROTOTYPE_KEYS.contains(&key) => Some((undefined(), "undefined")),
        _ => None,
    }
}

/// A tool result's content is text or a list of blocks; the text of either.
fn result_text(content: Option<&Js>) -> Value {
    match content {
        Some(Js::Str(s)) => string(s),
        Some(Js::Arr(parts)) => {
            let units: Vec<u16> = parts
                .iter()
                .filter_map(|part| text(obj(Some(part)).and_then(|p| p.get("text"))))
                .flatten()
                .copied()
                .collect();
            string(&units)
        }
        _ => json!(""),
    }
}

fn block(raw: &Js) -> Value {
    let Some(d) = obj(Some(raw)) else {
        return json!({ "type": "other", "raw": raw.to_value() });
    };
    let t = d.get("type");
    if is(t, "text") {
        json!({ "type": "text", "text": str_or_empty(d.get("text")) })
    } else if is(t, "thinking") {
        json!({ "type": "thinking", "text": str_or_empty(d.get("thinking")) })
    } else if is(t, "tool_use") {
        json!({
            "type": "tool_use",
            "id": str_or_empty(d.get("id")),
            "name": str_or_empty(d.get("name")),
            "input": obj_or_empty(d.get("input")),
        })
    } else if is(t, "tool_result") {
        json!({
            "type": "tool_result",
            "toolUseId": str_or_empty(d.get("tool_use_id")),
            "content": result_text(d.get("content")),
            "isError": d.get("is_error") == Some(&Js::Bool(true)),
        })
    } else {
        json!({ "type": "other", "raw": raw.to_value() })
    }
}

/// A subagent's events carry the id of the tool call that started it.
fn sidechain(d: &Js) -> bool {
    text(d.get("parent_tool_use_id")).is_some()
}

/// A message's content: a bare string is one text block.
fn blocks(message: Option<&Js>) -> Value {
    let content = obj(message).and_then(|m| m.get("content"));
    match content {
        Some(Js::Str(s)) => json!([{ "type": "text", "text": string(s) }]),
        Some(Js::Arr(items)) => Value::Array(items.iter().map(block).collect()),
        _ => json!([]),
    }
}

fn usage(raw: Option<&Js>) -> Value {
    let Some(u) = obj(raw) else {
        return undefined();
    };
    let count = |key| js_json::number(num(u.get(key)).unwrap_or(0.0));
    json!({
        "inputTokens": count("input_tokens"),
        "outputTokens": count("output_tokens"),
        "cacheReadTokens": count("cache_read_input_tokens"),
        "cacheCreationTokens": count("cache_creation_input_tokens"),
    })
}

fn strings(v: Option<&Js>) -> Value {
    Value::Array(
        list(v)
            .iter()
            .filter_map(|x| text(Some(x)))
            .map(string)
            .collect(),
    )
}

fn system(d: &Js, other: Value) -> Value {
    let subtype = d.get("subtype");
    if is(subtype, "init") {
        json!({
            "type": "init",
            "sessionId": str_or_empty(d.get("session_id")),
            "model": str_or_empty(d.get("model")),
            "permissionMode": str_or_empty(d.get("permissionMode")),
            "slashCommands": strings(d.get("slash_commands")),
            "skills": strings(d.get("skills")),
            "tools": strings(d.get("tools")),
        })
    } else if is(subtype, "compact_boundary") {
        let meta = obj(d.get("compact_metadata"));
        json!({
            "type": "compact_boundary",
            "trigger": str_or_undefined(meta.and_then(|m| m.get("trigger"))),
            "preTokens": num_or_undefined(meta.and_then(|m| m.get("pre_tokens"))),
        })
    } else {
        text(subtype).map_or(other, |s| json!({ "type": "system", "subtype": string(s) }))
    }
}

fn stream_event(d: &Js, other: Value) -> Value {
    let Some(event) = obj(d.get("event")) else {
        return other;
    };
    let Some(event_type) = text(event.get("type")) else {
        return other;
    };
    let delta = is(event.get("type"), "content_block_delta")
        .then(|| obj(event.get("delta")))
        .flatten();
    if let Some((kind, field)) = delta.and_then(|d| delta_kind(d.get("type")))
        && let Some(delta) = delta
    {
        return json!({
            "type": "delta",
            "kind": kind,
            "text": str_or_empty(delta.get(field)),
            "index": js_json::number(num(event.get("index")).unwrap_or(0.0)),
            "sidechain": sidechain(d),
        });
    }
    json!({ "type": "stream", "event": string(event_type) })
}

fn control_request(d: &Js) -> Value {
    let request = obj(d.get("request"));
    let field = |key| request.and_then(|r| r.get(key));
    let request_id = str_or_empty(d.get("request_id"));
    if is(field("subtype"), "can_use_tool") {
        return json!({
            "type": "permission_request",
            "requestId": request_id,
            "toolName": str_or_empty(field("tool_name")),
            "toolUseId": str_or_undefined(field("tool_use_id")),
            "input": obj_or_empty(field("input")),
            "suggestions": match field("permission_suggestions") {
                Some(s @ Js::Arr(_)) => s.to_value(),
                _ => json!([]),
            },
        });
    }
    json!({ "type": "control_request", "requestId": request_id, "subtype": str_or_empty(field("subtype")) })
}

fn control_response(d: &Js) -> Value {
    let response = obj(d.get("response"));
    let field = |key| response.and_then(|r| r.get(key));
    json!({
        "type": "control_response",
        "requestId": str_or_empty(field("request_id")),
        "ok": is(field("subtype"), "success"),
        "error": str_or_undefined(field("error")),
        "response": obj_or_empty(field("response")),
    })
}

fn from_object(d: &Js, line: &str) -> Value {
    let other = json!({ "type": "other", "raw": line });
    let t = d.get("type");
    if is(t, "system") {
        system(d, other)
    } else if is(t, "stream_event") {
        stream_event(d, other)
    } else if is(t, "assistant") {
        let message = d.get("message");
        json!({
            "type": "assistant",
            "content": blocks(message),
            "synthetic": is(obj(message).and_then(|m| m.get("model")), "<synthetic>"),
            "sidechain": sidechain(d),
        })
    } else if is(t, "user") {
        json!({ "type": "user", "content": blocks(d.get("message")), "sidechain": sidechain(d) })
    } else if is(t, "prompt_suggestion") {
        text(d.get("suggestion")).map_or(
            other,
            |s| json!({ "type": "suggestion", "text": string(s) }),
        )
    } else if is(t, "result") {
        json!({
            "type": "result",
            "sessionId": str_or_empty(d.get("session_id")),
            "subtype": str_or_empty(d.get("subtype")),
            "isError": d.get("is_error") == Some(&Js::Bool(true)),
            "result": str_or_empty(d.get("result")),
            "costUsd": num_or_undefined(d.get("total_cost_usd")),
            "durationMs": num_or_undefined(d.get("duration_ms")),
            "turns": num_or_undefined(d.get("num_turns")),
            "usage": usage(d.get("usage")),
        })
    } else if is(t, "control_request") {
        control_request(d)
    } else if is(t, "control_response") {
        control_response(d)
    } else {
        other
    }
}

/// Port of `parseStreamLine` (`src/agents/claude/stream/events.ts:241`): one stdout line as an event.
pub fn parse_stream_line(line: String) -> Result<serde_json::Value, String> {
    Ok(match parse(&line) {
        Some(d @ Js::Obj(_)) => from_object(&d, &line),
        _ => json!({ "type": "other", "raw": line }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types_a_text_delta() {
        let line = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":2,"delta":{"type":"text_delta","text":"hi"}}}"#;
        let event = parse_stream_line(line.into()).unwrap();
        assert_eq!(
            event,
            json!({ "type": "delta", "kind": "text", "text": "hi", "index": 2, "sidechain": false })
        );
    }

    #[test]
    fn keeps_a_line_it_cannot_read() {
        let event = parse_stream_line("not json".into()).unwrap();
        assert_eq!(event, json!({ "type": "other", "raw": "not json" }));
    }
}
