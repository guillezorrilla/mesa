//! Pass requests to one approved origin for a while. What is shown and kept is masked, and
//! anything for another origin is refused.
use super::{Server, http};
use crate::api::protocol::connect;
use crate::api::{Example, MASK, Pair, Request, Settings, import, store};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufReader, Cursor, Read, Write};
use std::net::TcpStream;
use std::time::Duration;
use url::Url;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Input {
    origin: String,
    minutes: u64,
    #[serde(default)]
    port: u16,
    private_ca: Option<String>,
}

pub(super) struct Capture {
    origin: Url,
    window: Duration,
    ca: Option<String>,
}

const FAILED: &str = "The approved origin did not answer.";

fn text(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => text.to_owned(),
        _ => MASK.into(),
    }
}

/// Credentials become variables, so the captured request can be sent once they are supplied.
fn named(headers: &[Pair]) -> Vec<Pair> {
    const OWN: [&str; 7] = [
        "host",
        "connection",
        "proxy-connection",
        "content-length",
        "accept-encoding",
        "transfer-encoding",
        "cookie",
    ];
    headers
        .iter()
        .filter(|row| !OWN.contains(&row.key.as_str()))
        .map(|row| {
            let mut row = row.clone();
            if store::credential_header(&row.key, "") || crate::api::credential_text(&row.value) {
                let scheme = row.value.split_once(' ').map(|(scheme, _)| scheme);
                let scheme = scheme.filter(|s| {
                    s.eq_ignore_ascii_case("bearer") || s.eq_ignore_ascii_case("basic")
                });
                let name = format!("{{{{{}}}}}", row.key);
                row.value = scheme.map_or(name.clone(), |scheme| format!("{scheme} {name}"));
            }
            row
        })
        .collect()
}

fn public(url: &Url) -> String {
    let mut shown = url[..url::Position::AfterPath].to_owned();
    for (i, part) in url.query().unwrap_or_default().split('&').enumerate() {
        if part.is_empty() {
            continue;
        }
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        shown.push(if i == 0 { '?' } else { '&' });
        if store::sensitive(key) || crate::api::credential_text(value) {
            shown.push_str(&format!("{key}={{{{{key}}}}}"));
        } else {
            shown.push_str(part);
        }
    }
    shown
}

impl Capture {
    pub fn start(input: Input) -> Result<(Self, u16), String> {
        let origin = Url::parse(&input.origin)
            .ok()
            .filter(|url| {
                matches!(url.scheme(), "http" | "https")
                    && url.has_host()
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.path() == "/"
                    && url.query().is_none()
            })
            .ok_or("Enter one HTTP or HTTPS origin, such as https://api.example.")?;
        if !(1..=60).contains(&input.minutes) {
            return Err("Capture for 1 to 60 minutes.".into());
        }
        crate::profile::managed::current().map_err(|_| "Check the managed configuration.")?;
        let capture = Self {
            origin,
            window: Duration::from_secs(input.minutes * 60),
            ca: input.private_ca,
        };
        Ok((capture, input.port))
    }

    /// The approved address of a request, or none for any other.
    fn target(&self, asked: &http::Asked, port: u16) -> Option<Url> {
        let url = if asked.target.starts_with('/') {
            if !asked.here(port) {
                return None;
            }
            // Parsed as a whole, so `//other.example` stays a path of the approved origin.
            Url::parse(&format!(
                "{}{}",
                self.origin.as_str().trim_end_matches('/'),
                asked.target
            ))
        } else {
            Url::parse(&asked.target)
        };
        url.ok().filter(|url| url.origin() == self.origin.origin())
    }

    fn pass(&self, asked: &http::Asked, url: &Url) -> Result<Vec<u8>, String> {
        let mut upstream = connect(url, self.ca.as_deref(), Duration::from_secs(60), FAILED)?;
        let authority = &url[url::Position::BeforeHost..url::Position::AfterPort];
        let mut head = format!(
            "{} {} HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\nAccept-Encoding: identity\r\nContent-Length: {}\r\n",
            asked.method,
            &url[url::Position::BeforePath..url::Position::AfterQuery],
            asked.body.len()
        );
        for row in &asked.headers {
            if !matches!(
                row.key.as_str(),
                "host"
                    | "connection"
                    | "proxy-connection"
                    | "accept-encoding"
                    | "content-length"
                    | "transfer-encoding"
                    | "expect"
            ) {
                head.push_str(&format!("{}: {}\r\n", row.key, row.value));
            }
        }
        head.push_str("\r\n");
        upstream
            .write_all(head.as_bytes())
            .and_then(|_| upstream.write_all(&asked.body))
            .and_then(|_| upstream.flush())
            .map_err(|_| FAILED)?;
        let mut reader = BufReader::new(upstream);
        let mut answer = vec![];
        // A peer that ends TLS without a notice has still sent its answer.
        let _ = reader
            .by_ref()
            .take(http::BODY + (64 << 10))
            .read_to_end(&mut answer);
        Ok(answer)
    }
}

impl Server for Capture {
    type Input = Input;

    fn window(&self) -> Option<Duration> {
        Some(self.window)
    }

    fn told(&self, _: &str) -> Result<Value, String> {
        Err("A capture takes no further input. Stop it to change the origin.".into())
    }

    fn serve(&self, stream: TcpStream, port: u16) -> Option<Value> {
        let asked = http::read(&stream)?;
        let Some(url) = self.target(&asked, port) else {
            http::reply(&stream, 403, &[], b"");
            return Some(json!({"type":"outside","method":asked.method}));
        };
        let answer = self.pass(&asked, &url);
        let parsed = answer.as_ref().ok().and_then(|bytes| {
            let mut reader = Cursor::new(&bytes[..]);
            let (first, headers) = http::head(&mut reader)?;
            let status: u16 = first.split(' ').nth(1)?.parse().ok()?;
            let body = if http::chunked(&headers) {
                http::dechunk(&mut reader)?
            } else {
                bytes[reader.position() as usize..].to_vec()
            };
            Some((status, headers, body))
        });
        let Some((status, mut headers, body)) = parsed else {
            http::reply(&stream, 502, &[], b"");
            let reason = answer.err().unwrap_or_else(|| FAILED.into());
            return Some(json!({"type":"failed","method":asked.method,"reason":reason}));
        };
        headers.retain(|h| {
            !matches!(
                h.key.as_str(),
                "content-length" | "transfer-encoding" | "connection" | "keep-alive"
            )
        });
        let sent: Vec<(&str, &str)> = headers
            .iter()
            .map(|h| (h.key.as_str(), h.value.as_str()))
            .collect();
        http::reply(&stream, status, &sent, &body);
        self.kept(asked, &url, status, headers, &body)
    }
}

impl Capture {
    fn kept(
        &self,
        asked: http::Asked,
        url: &Url,
        status: u16,
        response_headers: Vec<Pair>,
        body: &[u8],
    ) -> Option<Value> {
        let name = format!("{} {}", asked.method, url.path());
        let headers = named(&asked.headers);
        let example = Example {
            id: import::id().ok()?,
            name: status.to_string(),
            method: asked.method.clone(),
            url: public(url),
            headers: headers.clone(),
            body: text(&asked.body),
            status,
            response_headers,
            response_body: text(body),
        }
        .masked();
        let request = Request {
            id: import::id().ok()?,
            postman_id: None,
            name,
            folder: String::new(),
            client: None,
            method: asked.method,
            url: public(url),
            params: vec![],
            body_draft: None,
            headers,
            body: example.body.clone(),
            description: String::new(),
            settings: Settings::default(),
            auth: None,
            checks: vec![],
            examples: if example.fits() {
                vec![example]
            } else {
                vec![]
            },
            requires_script: false,
            runner_hooks: Default::default(),
        };
        Some(json!({"type":"exchange","status":status,"request":request}))
    }
}
