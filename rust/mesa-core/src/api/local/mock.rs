//! Answer with the saved example that fits best, or as the chosen condition says.
use super::{Server, handler::Handler, http};
use crate::api::{Example, MASK, Request};
use serde::Deserialize;
use serde_json::{Value, json};
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::Duration;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    requests: Vec<Request>,
    /// 0 takes any free port.
    #[serde(default)]
    port: u16,
    #[serde(default)]
    condition: Condition,
    /// A command that answers each call before the examples do. It is never saved.
    handler: Option<String>,
}

/// What goes wrong for every call until it is changed.
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
struct Condition {
    delay_ms: u64,
    /// Close the connection without an answer.
    disconnect: bool,
    /// Cut the body in half.
    malformed: bool,
    /// Answer with this status and no body.
    status: Option<u16>,
    /// 429 after this many calls.
    limit: Option<u32>,
}

impl Condition {
    fn validate(self) -> Result<Self, String> {
        if self.delay_ms > 60_000 || self.status.is_some_and(|s| !(200..=599).contains(&s)) {
            return Err("Use a delay up to 60000 ms and a status from 200 to 599.".into());
        }
        Ok(self)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
enum Told {
    Condition(Condition),
    /// Start counting calls again, and the handler with them.
    Reset {},
}

pub(super) struct Mock {
    examples: Vec<Example>,
    handler: Option<Handler>,
    state: Mutex<(Condition, u32)>,
}

/// The path and query of a saved URL, whose host is often a variable.
pub(super) fn route(url: &str) -> (&str, Vec<(String, String)>) {
    let url = url.split('#').next().unwrap_or_default();
    let (address, query) = url.split_once('?').unwrap_or((url, ""));
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let path = rest.find('/').map_or("/", |at| &rest[at..]);
    let query = url::form_urlencoded::parse(query.as_bytes());
    (path, query.into_owned().collect())
}

/// One point per literal part, or none when the paths differ.
fn path_score(saved: &str, asked: &str) -> Option<u32> {
    let (saved, asked) = (saved.trim_end_matches('/'), asked.trim_end_matches('/'));
    if saved.split('/').count() != asked.split('/').count() {
        return None;
    }
    saved
        .split('/')
        .zip(asked.split('/'))
        .try_fold(0, |score, (saved, asked)| {
            if saved == asked {
                Some(score + 1)
            } else {
                (saved.starts_with(':') || saved.contains("{{")).then_some(score)
            }
        })
}

/// Headers that describe the bytes on this connection, which Mesa writes itself.
fn framing(key: &str) -> bool {
    [
        "content-length",
        "content-encoding",
        "transfer-encoding",
        "connection",
    ]
    .iter()
    .any(|own| key.eq_ignore_ascii_case(own))
}

fn same_body(saved: &str, asked: &[u8]) -> bool {
    let json = |bytes: &[u8]| serde_json::from_slice::<Value>(bytes).ok();
    saved.as_bytes() == asked
        || json(saved.as_bytes()).is_some_and(|saved| json(asked) == Some(saved))
}

impl Mock {
    pub fn start(input: Input) -> Result<(Self, u16), String> {
        let examples: Vec<Example> = input
            .requests
            .into_iter()
            .flat_map(|request| request.examples)
            .collect();
        if examples.is_empty() && input.handler.is_none() {
            return Err("Save an example of a response first.".into());
        }
        crate::api::example::valid(&examples)?;
        let state = Mutex::new((input.condition.validate()?, 0));
        let handler = input.handler.as_deref().map(Handler::new).transpose()?;
        let mock = Self {
            examples,
            handler,
            state,
        };
        Ok((mock, input.port))
    }

    /// The method and path must fit. Then query, body, headers and literal path parts rank.
    fn find(&self, asked: &http::Asked) -> Option<&Example> {
        let (path, query) = route(&asked.target);
        let wanted = asked.header("x-mock-response-name");
        let code = asked.header("x-mock-response-code");
        let score = |example: &Example| {
            let (saved, saved_query) = route(&example.url);
            if example.method != asked.method
                || wanted.is_some_and(|name| name != example.name)
                || code.is_some_and(|code| code != example.status.to_string())
            {
                return None;
            }
            let mut score = path_score(saved, path)?;
            score += 10 * saved_query.iter().filter(|row| query.contains(row)).count() as u32;
            if saved_query.len() == query.len() {
                score += 5;
            }
            if same_body(&example.body, &asked.body) {
                score += 10;
            }
            let shared = |row: &&crate::api::Pair| {
                row.enabled
                    && row.value != MASK
                    && asked.header(&row.key.to_ascii_lowercase()) == Some(row.value.as_str())
            };
            Some(score + example.headers.iter().filter(shared).count() as u32)
        };
        let mut best: Option<(u32, &Example)> = None;
        for example in &self.examples {
            if let Some(score) = score(example)
                && best.is_none_or(|(most, _)| score > most)
            {
                best = Some((score, example));
            }
        }
        best.map(|(_, example)| example)
    }
}

impl Server for Mock {
    type Input = Input;

    fn window(&self) -> Option<Duration> {
        None
    }

    fn told(&self, line: &str) -> Result<Value, String> {
        let told = serde_json::from_str(line)
            .map_err(|_| "Send a condition or reset as one JSON object per line.")?;
        let mut state = self.state.lock().map_err(|_| "The mock stopped.")?;
        match told {
            Told::Condition(condition) => state.0 = condition.validate()?,
            Told::Reset {} => {
                state.1 = 0;
                if let Some(handler) = &self.handler {
                    handler.reset();
                }
            }
        }
        Ok(json!({"type":"set","calls":state.1}))
    }

    fn serve(&self, stream: TcpStream, port: u16) -> Option<Value> {
        let asked = http::read(&stream)?;
        if !asked.here(port) {
            http::reply(&stream, 403, &[], b"");
            return None;
        }
        let (condition, calls) = {
            let mut state = self.state.lock().ok()?;
            state.1 += 1;
            (state.0.clone(), state.1)
        };
        std::thread::sleep(Duration::from_millis(condition.delay_ms));
        let found = self.find(&asked);
        let event = |status: Option<u16>| {
            // The query stays out, as it can hold a credential.
            json!({"type":"call","sequence":calls,"receivedAt":crate::shared::state::now_ms(),
                "method":asked.method,"path":route(&asked.target).0,
                "example":found.map(|e| &e.name),"status":status})
        };
        let handled = |status| {
            let mut event = event(status);
            event["example"] = Value::Null;
            event["handler"] = json!(true);
            event
        };
        if condition.disconnect {
            return Some(event(None));
        }
        let limited = condition.limit.is_some_and(|most| calls > most);
        if let Some(status) = limited.then_some(429).or(condition.status) {
            let headers: &[_] = if limited {
                &[("Retry-After", "1")]
            } else {
                &[]
            };
            http::reply(&stream, status, headers, b"");
            return Some(event(Some(status)));
        }
        if let Some(handler) = &self.handler {
            let json = [("Content-Type", "application/json")];
            match handler.answer(&asked) {
                Ok(None) => {}
                Ok(Some(reply)) => {
                    let mut headers: Vec<(&str, &str)> = reply
                        .headers
                        .iter()
                        .map(|(key, value)| (key.as_str(), value.as_str()))
                        .filter(|(key, _)| !framing(key))
                        .collect();
                    if !(reply.body.is_string() || reply.body.is_null())
                        && !headers
                            .iter()
                            .any(|(key, _)| key.eq_ignore_ascii_case("content-type"))
                    {
                        headers.extend(json);
                    }
                    let text = reply.text();
                    let mut body = text.as_bytes();
                    if condition.malformed {
                        body = &body[..body.len() / 2];
                    }
                    http::reply(&stream, reply.status, &headers, body);
                    return Some(handled(Some(reply.status)));
                }
                Err((status, reason)) => {
                    let body = json!({"error":reason}).to_string();
                    http::reply(&stream, status, &json, body.as_bytes());
                    return Some(handled(Some(status)));
                }
            }
        }
        let Some(example) = found else {
            let body = br#"{"error":"No saved example matches this request."}"#;
            http::reply(&stream, 404, &[("Content-Type", "application/json")], body);
            return Some(event(Some(404)));
        };
        let headers: Vec<(&str, &str)> = example
            .response_headers
            .iter()
            .filter(|h| h.enabled && h.value != MASK && !h.value.contains(['\r', '\n']))
            .map(|h| (h.key.as_str(), h.value.as_str()))
            // The saved body is decoded text of its own length.
            .filter(|(key, _)| !framing(key))
            .collect();
        let mut body = example.response_body.as_bytes();
        if condition.malformed {
            body = &body[..body.len() / 2];
        }
        http::reply(&stream, example.status, &headers, body);
        Some(event(Some(example.status)))
    }
}
