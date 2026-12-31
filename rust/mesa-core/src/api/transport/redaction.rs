//! Replace only sensitive JSON value spans. Streams are all-or-nothing.
use super::{MASK, Response, sensitive};
use serde::{Deserialize, de::IgnoredAny};

pub(super) fn body(response: &Response, unsafe_text: &impl Fn(&str) -> bool) -> Option<String> {
    let text = &response.body;
    if unsafe_text(text) {
        return Some(MASK.into());
    }
    if let Ok(replacement) = scrub(text, unsafe_text) {
        return replacement;
    }

    let mime = response
        .headers
        .iter()
        .find(|row| row.key == "content-type")
        .map(|row| row.value.to_ascii_lowercase())
        .unwrap_or_default();
    let text = text.trim_start_matches('\u{feff}');
    let clean =
        |record: &str| record.trim().is_empty() || matches!(scrub(record, unsafe_text), Ok(None));
    let safe = if text.contains('\x1e') {
        text.split('\x1e').all(clean)
    } else if mime.contains("json") {
        text.lines().all(clean)
    } else if mime.contains("event-stream")
        || text
            .split(['\r', '\n'])
            .any(|line| line.trim_start().starts_with("data:"))
    {
        clean_events(text, clean)
    } else {
        text.lines().all(|line| !structured(line) || clean(line))
    };
    (!safe).then(|| MASK.into())
}

// A missing opening brace or a bad prefix must not hide a credential field.
fn structured(line: &str) -> bool {
    line.trim_start().starts_with(['{', '[', '"'])
        || (line.contains('{') && line.contains('"'))
        || line.split_once(':').is_some_and(|(key, _)| {
            key.trim_end().ends_with('"') || sensitive(key.trim().trim_matches('\''))
        })
}

fn clean_events(text: &str, clean: impl Fn(&str) -> bool) -> bool {
    let mut data = String::new();
    let lines = text.replace("\r\n", "\n").replace('\r', "\n");
    for line in lines.split('\n').chain([""]) {
        if line.is_empty() {
            let event = data.trim();
            if event != "[DONE]"
                && (event.lines().any(structured) || sensitive(event))
                && !clean(event)
            {
                return false;
            }
            data.clear();
        } else if let Some(value) = line.trim_start().strip_prefix("data:") {
            data.push_str(value.strip_prefix(' ').unwrap_or(value));
            data.push('\n');
        } else if structured(line) && !clean(line) {
            return false;
        }
    }
    true
}

fn token<'a, T: Deserialize<'a>>(text: &'a str) -> Result<(T, usize), ()> {
    let mut read = serde_json::Deserializer::from_str(text).into_iter::<T>();
    let value = read.next().ok_or(())?.map_err(|_| ())?;
    Ok((value, read.byte_offset()))
}

// Record resolved JSON and GraphQL credentials before a server can echo them under another key.
// Scan each value span separately so repeated keys cannot hide an earlier credential.
pub(in crate::api::transport) fn credentials(mut text: &str, private: &mut Vec<String>) {
    while let Some(start) = text.find('"') {
        text = &text[start..];
        let Ok((key, len)) = token::<String>(text) else {
            break;
        };
        text = &text[len..];
        if sensitive(&key)
            && let Some(rest) = text.trim_start().strip_prefix(':')
            && let Ok((value, size)) = token::<serde_json::Value>(rest)
        {
            collect(value, private);
            text = &rest[size..];
        }
    }

    fn collect(value: serde_json::Value, private: &mut Vec<String>) {
        use serde_json::Value;
        match value {
            Value::Object(fields) => fields
                .into_iter()
                .for_each(|(_, child)| collect(child, private)),
            Value::Array(items) => items.into_iter().for_each(|child| collect(child, private)),
            Value::String(text) => private.push(text),
            Value::Number(n) => private.push(n.to_string()),
            _ => {}
        }
    }
}

pub(super) fn scrub(text: &str, unsafe_text: &impl Fn(&str) -> bool) -> Result<Option<String>, ()> {
    // Validate without building a map or converting numbers. Only keys can precede a colon.
    serde_json::from_str::<IgnoredAny>(text).map_err(|_| ())?;
    let mut output = String::new();
    let mut copied = 0;
    let mut pos = 0;
    while let Some(offset) = text[pos..].find('"') {
        let mut start = pos + offset;
        let (decoded, len) = token::<String>(&text[start..])?;
        pos = start + len;
        if let Some(value) = text[pos..].trim_start().strip_prefix(':') {
            if unsafe_text(&decoded) {
                return Ok(Some(MASK.into()));
            }
            if !sensitive(&decoded) {
                continue;
            }
            let value = value.trim_start();
            start = text.len() - value.len();
            pos = start + token::<IgnoredAny>(value)?.1;
        } else if !unsafe_text(&decoded) {
            continue;
        }
        output.push_str(&text[copied..start]);
        output.push('"');
        output.push_str(MASK);
        output.push('"');
        copied = pos;
    }
    Ok((copied > 0).then(|| {
        output.push_str(&text[copied..]);
        output
    }))
}

#[cfg(test)]
mod tests {
    use crate::api::transport::{exchange::redact, parse};

    #[test]
    fn a_live_check_uses_the_received_type_and_keeps_reflected_values_hidden() {
        use crate::api::{Check, JsonType, transport};
        let wire = b"HTTP/2 200\r\nSet-Cookie: session=example\r\n\r\n{\"token\":null,\"id\":7}";
        let (mut response, _, _) = parse(wire, 0, None, false).unwrap();
        let tests = [
            Check::JsonType {
                pointer: "/token".into(),
                r#type: JsonType::String,
            },
            Check::JsonType {
                pointer: "/token".into(),
                r#type: JsonType::Null,
            },
            Check::JsonPointer("/id".into()),
        ];
        redact(&mut response, vec![], &tests);
        assert!(!response.outcomes[0].passed);
        assert!(response.outcomes[1].passed);
        transport::recheck(&mut response, &tests, vec![]);
        assert!(response.outcomes[0].actual.contains("Unavailable"));
        assert!(response.outcomes[1].actual.contains("Unavailable"));
        assert!(response.outcomes[2].passed);

        let secret = "long-private-value".repeat(20);
        response.body = format!(r#"{{"id":"{secret}"}}"#);
        // Turned around, the check would show the start of the value it is given.
        let around = [Check::Not(Box::new(Check::BodyContains(secret.clone())))];
        let mut other = response.clone();
        redact(&mut other, vec![secret.clone()], &around);
        assert_eq!(other.outcomes[0].expected, "[redacted]");
        redact(&mut response, vec![secret], &tests);
        assert!(response.outcomes[2].passed);
        assert_eq!(response.outcomes[2].actual, "Hidden");
        assert!(
            !serde_json::to_string(&response)
                .unwrap()
                .contains("long-private")
        );
        transport::recheck(&mut response, &tests, vec![]);
        assert!(response.outcomes[2].actual.contains("Unavailable"));
    }

    fn body(mime: &str, text: &str) -> String {
        let wire = format!("HTTP/2 200\r\nContent-Type: {mime}\r\n\r\n{text}");
        let (mut response, _, _) = parse(wire.as_bytes(), 0, None, false).unwrap();
        redact(&mut response, vec!["invented-only".into()], &[]);
        response.body
    }

    #[test]
    fn preserves_every_byte_outside_sensitive_json_values() {
        let input = r#"  { "id": 123456789012345678901234567890, "id": -0.00e+03,
 "token" : 123 , "token": {"a":[1,2]}, "p\u0061ss": false,
 "list": [ "  BEARER abc", {"auth":null}, "invented\u002donly", "a\"b: c", 1e999 ] }
"#;
        let expected = r#"  { "id": 123456789012345678901234567890, "id": -0.00e+03,
 "token" : "[redacted]" , "token": "[redacted]", "p\u0061ss": "[redacted]",
 "list": [ "[redacted]", {"auth":"[redacted]"}, "[redacted]", "a\"b: c", 1e999 ] }
"#;
        assert_eq!(body("application/json", input), expected);
    }

    #[test]
    fn masks_sensitive_or_malformed_stream_records() {
        assert_eq!(
            body("text/event-stream", "data: auth: sample\n\n"),
            "[redacted]"
        );
        assert_eq!(
            body("text/plain", "{}\nbad {\"pass\":\"sample\""),
            "[redacted]"
        );
        for (mime, clean, sensitive, malformed) in [
            (
                "text/event-stream",
                "event: next\r\ndata: {\r\ndata: \"ok\": true}\r\n\r\ndata: [DONE]\n\n",
                "data: {\r\n: comment\r\ndata: \"session\": \"sample\"\r\ndata: }",
                "data: {\ndata: \"p\\u0061ss\": \"sample\"",
            ),
            (
                "application/json-seq",
                "\x1e{\n\"ok\":true\n}\n\x1e42\n",
                "\x1e{}\n\x1e{\"key\":\"sample\"}\n",
                "\x1e{\n\"auth\":\"sample\"",
            ),
            (
                "application/x-ndjson",
                "{}\n{\"ok\":true}\n",
                "{}\n{\"pass\":\"sample\"}\n",
                "{}\n{\"sessionid\":\"sample\"",
            ),
        ] {
            assert_eq!(body(mime, clean), clean);
            for record in [sensitive, malformed] {
                assert_eq!(body(mime, record), "[redacted]");
                assert_eq!(body("text/plain", record), "[redacted]");
            }
        }
    }
}
