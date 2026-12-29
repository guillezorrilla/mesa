//! A single explicit send. Only the resolved request goes to curl, on stdin.
use super::{Pair, Request, Response, model::token};
use crate::shared::{net::http, process};
use std::collections::HashMap;
use std::process::Command;
use std::time::Instant;
use url::Url;

const MAX_BODY: usize = 1 << 20;
const MAX_HEADERS: usize = 128 << 10;
const MAX_RESPONSE: usize = 4 << 20;
const INVALID_URL: &str = "Enter an HTTP or HTTPS URL without embedded credentials.";
const TIMEOUT: &str = "Request timed out.";

// Expand once. A value that happens to contain a template is literal data.
fn expand(mut text: &str, vars: &HashMap<&str, &str>, limit: usize) -> Result<String, String> {
    let mut out = String::new();
    let mut append = |part: &str| {
        if part.len() > limit - out.len() {
            return Err("Resolved request field is too large.");
        }
        out.push_str(part);
        Ok(())
    };
    while let Some((before, rest)) = text.split_once("{{") {
        let (name, after) = rest.split_once("}}").ok_or("Unclosed request variable.")?;
        append(before)?;
        append(
            vars.get(name.trim())
                .ok_or("Define all request variables before sending.")?,
        )?;
        text = after;
    }
    append(text)?;
    if out.contains('\0') {
        return Err("Request fields cannot contain NUL.".into());
    }
    Ok(out)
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

fn headers(rows: &[Pair], vars: &HashMap<&str, &str>) -> Result<String, String> {
    let mut lines = String::new();
    for h in rows.iter().filter(|h| h.enabled) {
        if h.key.is_empty() && h.value.is_empty() {
            continue;
        }
        let key = expand(&h.key, vars, MAX_HEADERS)?;
        let value = expand(&h.value, vars, MAX_HEADERS)?;
        if !token(&key) || value.chars().any(|c| c.is_control() && c != '\t') {
            return Err("Invalid HTTP header name or value.".into());
        }
        if matches!(
            key.to_ascii_lowercase().as_str(),
            "host" | "content-length" | "transfer-encoding"
        ) {
            return Err("Host, Content-Length and Transfer-Encoding are set automatically.".into());
        }
        // curl uses a trailing semicolon to send an explicitly empty value.
        let line = if value.is_empty() {
            format!("{key};")
        } else {
            format!("{key}: {value}")
        };
        lines.push_str(&format!("header = {}\n", http::quoted(&line)));
        if lines.len() > MAX_HEADERS {
            return Err("Request headers are too large.".into());
        }
    }
    Ok(lines)
}

pub fn send(request: &Request, variables: &[Pair]) -> Result<Response, String> {
    request.validate()?;
    crate::profile::managed::current().map_err(|_| "Check the managed configuration.")?;
    let vars = variables
        .iter()
        .filter(|p| p.enabled && !p.key.trim().is_empty())
        .map(|p| (p.key.trim(), p.value.as_str()))
        .collect();
    let mut url = endpoint(&expand(&request.url, &vars, MAX_HEADERS)?, None)?;
    let mut method = request.method.as_str();
    if method.len() > 128 || method.eq_ignore_ascii_case("CONNECT") {
        return Err("Unsupported HTTP method.".into());
    }
    let mut body = expand(&request.body, &vars, MAX_BODY)?;
    if method == "HEAD" && !body.is_empty() {
        return Err("Remove the body from the HEAD request.".into());
    }
    let settings = &request.settings;
    let mut config = headers(&request.headers, &vars)?;
    if !settings.verify_tls {
        config.push_str("insecure\n");
    }
    match settings.http_version.as_str() {
        "HTTP/1.1" => config.push_str("http1.1\n"),
        "HTTP/2" => config.push_str("http2\n"),
        _ => {}
    }

    let started = Instant::now();
    let mut redirects = 0;
    loop {
        let elapsed = || started.elapsed().as_millis() as u64;
        let remaining = settings.timeout_ms.saturating_sub(elapsed());
        if remaining == 0 {
            return Err(TIMEOUT.into());
        }
        let mut input = format!(
            "silent\ninclude\ngloboff\nno-location\nproto = \"=http,https\"\n\
             max-time = {}.{:03}\nmax-filesize = {MAX_RESPONSE}\n\
             url = {}\nrequest = {}\n{config}",
            remaining / 1000,
            remaining % 1000,
            http::quoted(url.as_str()),
            http::quoted(method)
        );
        if method == "HEAD" {
            input.push_str("head\n");
        } else if !body.is_empty() {
            // data-raw treats a leading @ as text, never as a local filename.
            input.push_str(&format!("data-raw = {}\n", http::quoted(&body)));
        }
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
            return Err(if elapsed() >= settings.timeout_ms {
                TIMEOUT
            } else {
                "Request failed. Check the connection, TLS settings and 4 MiB response limit."
            }
            .into());
        }
        let response = parse(&out, elapsed())?;
        let location = response.headers.iter().find(|h| h.key == "location");
        let Some(location) = location.filter(|_| {
            settings.follow_redirects && matches!(response.status, 301 | 302 | 303 | 307 | 308)
        }) else {
            return Ok(response);
        };
        if redirects >= settings.max_redirects {
            return Err("Redirect limit reached.".into());
        }
        url = endpoint(&location.value, Some(&url))?;
        if (matches!(response.status, 301 | 302) && method == "POST")
            || (response.status == 303 && method != "HEAD")
        {
            method = "GET";
            body.clear();
        }
        redirects += 1;
    }
}

// Only skip interim responses. A redirect body can itself begin with "HTTP/".
fn parse(out: &[u8], elapsed_ms: u64) -> Result<Response, String> {
    let invalid = "Invalid or oversized HTTP response.";
    let mut rest = out;
    loop {
        let end = rest
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or(invalid)?;
        let head = &rest[..end];
        rest = &rest[end + 4..];
        if out.len() - rest.len() > MAX_HEADERS {
            return Err(invalid.into());
        }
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
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_resolved_headers_without_reporting_values() {
        let row = Pair {
            key: "{{key}}".into(),
            value: "{{value}}".into(),
            enabled: true,
            description: String::new(),
        };
        let rows = [row];
        let mut vars = HashMap::from([("key", "X-Test"), ("value", "{{literal}}")]);
        assert_eq!(
            headers(&rows, &vars).unwrap(),
            "header = \"X-Test: {{literal}}\"\n"
        );
        assert!(expand("{{missing}}", &vars, MAX_BODY).is_err());
        assert!(expand("{{value}}{{value}}", &vars, 12).is_err());
        vars.insert("key", "@file");
        assert!(headers(&rows, &vars).is_err());
        vars.insert("key", "X-Test");
        vars.insert("value", "secret\r\nExtra: value");
        assert!(!headers(&rows, &vars).unwrap_err().contains("secret"));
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
