//! A single explicit send. Only the resolved request goes to curl, on stdin.
mod request;

use super::{Pair, Request, Response};
use crate::shared::{net::http, process};
use request::Resolved;
use std::process::Command;
use std::time::Instant;
use url::Url;

const MAX_HEADERS: usize = 128 << 10;
const MAX_RESPONSE: usize = 4 << 20;
const INVALID_URL: &str = "Enter an HTTP or HTTPS URL without embedded credentials.";
const TIMEOUT: &str = "Request timed out.";

pub fn send(request: &Request, variables: &[Pair]) -> Result<Response, String> {
    request.validate()?;
    crate::profile::managed::current().map_err(|_| "Check the managed configuration.")?;
    let mut hop = Resolved::new(request, variables)?;
    let settings = &request.settings;
    let started = Instant::now();
    let mut remaining = settings.max_redirects;
    loop {
        let mut response = execute(&hop, started, settings.timeout_ms)?;
        if !settings.follow_redirects || !redirect(&mut hop, &response, remaining)? {
            response.outcomes = super::checks::evaluate(&request.checks, &response);
            return Ok(response);
        }
        remaining -= 1;
    }
}

fn execute(hop: &Resolved<'_>, started: Instant, timeout_ms: u64) -> Result<Response, String> {
    let elapsed = || started.elapsed().as_millis() as u64;
    let remaining = timeout_ms.saturating_sub(elapsed());
    if remaining == 0 {
        return Err(TIMEOUT.into());
    }
    let input = hop.curl_input(remaining);
    let mut command = Command::new(process::program(http::CURL));
    command.env_clear().args(["-q", "-K", "-"]);
    let (ok, out) = process::bytes_of(
        &mut command,
        remaining.div_ceil(1000) + 1,
        Some(&input),
        (MAX_RESPONSE + MAX_HEADERS + 1) as u64,
    )
    .ok_or("Could not start curl.")?
    .ok_or(TIMEOUT)?;
    if !ok {
        return Err(if elapsed() >= timeout_ms {
            TIMEOUT
        } else {
            "Request failed. Check the connection, TLS settings and 4 MiB response limit."
        }
        .into());
    }
    parse(&out, elapsed())
}

fn redirect(hop: &mut Resolved<'_>, response: &Response, remaining: usize) -> Result<bool, String> {
    if !matches!(response.status, 301 | 302 | 303 | 307 | 308) {
        return Ok(false);
    }
    let Some(location) = response.headers.iter().find(|h| h.key == "location") else {
        return Ok(false);
    };
    if remaining == 0 {
        return Err("Redirect limit reached.".into());
    }
    hop.url = endpoint(&location.value, Some(&hop.url))?;
    if (matches!(response.status, 301 | 302) && hop.method == "POST")
        || (response.status == 303 && hop.method != "HEAD")
    {
        hop.method = "GET";
        hop.body.clear();
    }
    Ok(true)
}

fn endpoint(raw: &str, from: Option<&Url>) -> Result<Url, String> {
    if raw.chars().any(char::is_control) || raw.contains('\\') {
        return Err(INVALID_URL.into());
    }
    let url = Url::options()
        .base_url(from)
        .parse(raw)
        .map_err(|_| INVALID_URL)?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(INVALID_URL.into());
    }
    if from.is_some_and(|base| base.origin() != url.origin()) {
        return Err("Stopped a redirect to a different origin.".into());
    }
    Ok(url)
}

// Only skip interim responses. A redirect body can itself begin with "HTTP/".
fn parse(out: &[u8], elapsed_ms: u64) -> Result<Response, String> {
    let invalid = "Invalid or oversized HTTP response.";
    let mut rest = out;
    let mut remaining = MAX_HEADERS;
    loop {
        let end = rest[..rest.len().min(remaining)]
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or(invalid)?;
        let head = &rest[..end];
        rest = &rest[end + 4..];
        remaining -= end + 4;
        let (status, headers) = http::head_of(&String::from_utf8_lossy(head)).ok_or(invalid)?;
        if (100..200).contains(&status) && status != 101 {
            continue;
        }
        if rest.len() > MAX_RESPONSE {
            return Err(invalid.into());
        }
        return Ok(Response {
            status,
            elapsed_ms,
            headers: headers
                .into_iter()
                .map(|(key, value)| Pair {
                    key,
                    value,
                    enabled: true,
                    description: String::new(),
                })
                .collect(),
            body: String::from_utf8_lossy(rest).into_owned(),
            bytes: rest.len(),
            outcomes: vec![],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirect_keeps_the_request_on_307_and_drops_the_body_on_303() {
        let request: Request = serde_json::from_value(serde_json::json!({
            "id":"r","name":"Submit","folder":"","description":"","method":"POST",
            "url":"https://example.test/create","headers":[],"body":"@literal",
            "settings":crate::api::Settings::default()
        }))
        .unwrap();
        let mut hop = Resolved::new(&request, &[]).unwrap();
        let mut response = parse(b"HTTP/2 307\r\nLocation: /next\r\n\r\n", 0).unwrap();
        assert!(redirect(&mut hop, &response, 0).is_err());
        assert!(redirect(&mut hop, &response, 2).unwrap());
        assert_eq!(hop.url.path(), "/next");
        assert!(hop.curl_input(500).contains("data-raw = \"@literal\""));
        response.status = 303;
        assert!(redirect(&mut hop, &response, 1).unwrap());
        assert_eq!(hop.method, "GET");
        assert!(!hop.curl_input(500).contains("data-raw"));
    }

    #[test]
    fn redirects_cannot_forward_request_data_to_another_origin() {
        let base = Url::parse("https://example.test/a/b").unwrap();
        assert_eq!(endpoint("../ok", Some(&base)).unwrap().path(), "/ok");
        for target in [
            "//other.test",
            "https://example.test:444",
            "http://example.test",
            "file:///tmp/x",
            "https://user@example.test",
        ] {
            assert!(endpoint(target, Some(&base)).is_err());
        }
        let out =
            b"HTTP/1.1 100 Continue\r\n\r\nHTTP/2 302\r\nLocation: /x\r\n\r\nHTTP/2 200\r\n\r\n";
        let response = parse(out, 10).unwrap();
        assert_eq!(response.status, 302);
        assert_eq!(response.body, "HTTP/2 200\r\n\r\n");
    }
}
