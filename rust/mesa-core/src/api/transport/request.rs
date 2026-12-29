//! Resolve templates once and serialize each hop as curl configuration on stdin.
use super::{MAX_HEADERS, MAX_RESPONSE, Pair, Request, endpoint};
use crate::api::model::token;
use crate::shared::net::http;
use std::collections::HashMap;
use url::Url;

const MAX_BODY: usize = 1 << 20;

pub(super) struct Resolved<'a> {
    pub url: Url,
    pub method: &'a str,
    pub body: String,
    options: String,
}

impl<'a> Resolved<'a> {
    pub fn new(request: &'a Request, variables: &[Pair]) -> Result<Self, String> {
        let vars = variables
            .iter()
            .filter(|p| p.enabled && !p.key.trim().is_empty())
            .map(|p| (p.key.trim(), p.value.as_str()))
            .collect();
        let url = endpoint(&expand(&request.url, &vars, MAX_HEADERS)?, None)?;
        let method = request.method.as_str();
        if method.len() > 128 || method.eq_ignore_ascii_case("CONNECT") {
            return Err("Unsupported HTTP method.".into());
        }
        let body = expand(&request.body, &vars, MAX_BODY)?;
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

        Ok(Self {
            url,
            method,
            body,
            options: config,
        })
    }

    pub fn curl_input(&self, remaining: u64) -> String {
        let Self {
            url,
            method,
            body,
            options,
        } = self;
        let mut input = format!(
            "silent\ninclude\ngloboff\nno-location\nproto = \"=http,https\"\n\
             max-time = {}.{:03}\nmax-filesize = {MAX_RESPONSE}\n\
             url = {}\nrequest = {}\n{options}",
            remaining / 1000,
            remaining % 1000,
            http::quoted(url.as_str()),
            http::quoted(method)
        );
        if *method == "HEAD" {
            input.push_str("head\n");
        } else if !body.is_empty() {
            // data-raw treats a leading @ as text, never as a local filename.
            input.push_str(&format!("data-raw = {}\n", http::quoted(body)));
        }
        input
    }
}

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
}
