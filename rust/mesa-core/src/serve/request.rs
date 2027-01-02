//! One request line of `mesa serve`, and the answer to a line that is none.

use std::time::Duration;

use serde_json::{Value, json};

pub struct Request {
    pub id: Value,
    pub args: Option<Vec<String>>,
    pub stdin: String,
    pub wants: Wants,
    /// How long without a line means that the caller is gone (serve/changes.rs).
    pub quiet: Option<Duration>,
    /// How long the call may run.
    pub limit: Option<Duration>,
}

/// What a caller with this stream alone asks for (serve/open.rs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wants {
    Answer,
    Ask { person: bool },
    Follow,
    Events,
}

/// serve.ts `parseRequest`: `args` is missing when the line is no request, `id` null when it has
/// none (a number, as JSON.stringify writes it back). `None` when JSON.parse could read it apart.
pub fn parse_request(line: &str) -> Option<Request> {
    let none = |id: Value| Request {
        id,
        args: None,
        stdin: String::new(),
        wants: Wants::Answer,
        quiet: None,
        limit: None,
    };
    let Some(value) = crate::shared::formats::js_json::parse(line)? else {
        return Some(none(Value::Null));
    };
    let Value::Object(map) = value else {
        return Some(none(Value::Null));
    };
    let id = match map.get("id") {
        Some(id @ Value::Number(_)) => crate::shared::formats::js_json::number(
            crate::shared::formats::js_json::number_value(id),
        ),
        _ => return Some(none(Value::Null)),
    };
    let args = match map.get("args") {
        Some(Value::Array(items)) => items
            .iter()
            .map(|a| a.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>(),
        _ => None,
    };
    let stdin = match map.get("stdin") {
        None | Some(Value::Null) => Some(String::new()),
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    };
    let is = |key: &str| map.get(key) == Some(&Value::Bool(true));
    let wants = match () {
        () if is("events") => Wants::Events,
        () if is("follow") => Wants::Follow,
        // Only `mesa --machine` asks: an agent may have run it, and an older one does not say.
        () if is("ask") => Wants::Ask {
            person: is("person"),
        },
        () => Wants::Answer,
    };
    let number = |key: &str| map.get(key).and_then(Value::as_u64);
    let quiet = number("quiet").map(Duration::from_secs);
    let limit = number("limitMs").map(Duration::from_millis);
    if wants == Wants::Events {
        return Some(Request {
            wants,
            quiet,
            ..none(id)
        });
    }
    Some(match (args, stdin) {
        (Some(args), Some(stdin)) => Request {
            id,
            args: Some(args),
            stdin,
            wants,
            quiet,
            limit,
        },
        _ => none(id),
    })
}

/// serve.ts `refused`: a usage failure as the envelope a `--json` call prints.
pub fn refused(message: &str) -> (u8, String) {
    let failed = json!({"ok": false, "error": {"code": "usage", "message": message}});
    (
        2,
        format!("{}\n", crate::shared::formats::js_json::compact(&failed)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_parse_as_serve_ts_reads_them() {
        let r = parse_request(r#"{"id":1.0,"args":["x"],"stdin":null}"#).unwrap();
        assert_eq!(crate::shared::formats::js_json::compact(&r.id), "1");
        assert_eq!(
            (r.args, r.stdin),
            (Some(vec!["x".to_owned()]), String::new())
        );
        let r = parse_request(r#"{"id":2,"args":[1]}"#).unwrap();
        assert_eq!((r.id, r.args), (json!(2), None));
        assert!(parse_request("[1]").unwrap().id.is_null());
        assert!(
            parse_request(r#"{"id":"1","args":[]}"#)
                .unwrap()
                .args
                .is_none()
        );
        let lone = ["{\"id\":1,\"args\":[\"\\", "ud800\"]}"].concat();
        assert!(parse_request(&lone).is_none());
    }
}
