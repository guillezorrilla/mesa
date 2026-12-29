//! A shareable POSIX template. Never expand profile or send-only variable values here.
use super::{Pair, Request, model::token, sensitive, store::placeholder};
use crate::decisions::guardrail::patterns::secret_in;
use crate::shared::process::shell_word;

fn address(raw: &str) -> Result<String, String> {
    let invalid = "Enter an HTTP or HTTPS URL or a base URL variable without credentials.";
    let raw = raw.split('#').next().unwrap_or_default();
    let (base, query) = raw.split_once('?').unwrap_or((raw, ""));
    if raw.chars().any(char::is_control)
        || base.contains(['@', '\\'])
        || secret_in(base.as_bytes()).is_some()
    {
        return Err(invalid.into());
    }
    if base.starts_with("{{") {
        if !base.contains("}}") {
            return Err(invalid.into());
        }
    } else {
        let parsed = url::Url::parse(base).map_err(|_| invalid)?;
        if !matches!(parsed.scheme(), "https" | "http") || !parsed.has_host() {
            return Err(invalid.into());
        }
    }

    let mut out = base.to_owned();
    for (i, part) in query.split('&').filter(|part| !part.is_empty()).enumerate() {
        out.push(if i == 0 { '?' } else { '&' });
        if !part.contains('=') {
            out.push_str("{{query}}");
            continue;
        }
        let (key, value) = url::form_urlencoded::parse(part.as_bytes())
            .next()
            .ok_or(invalid)?;
        out.extend(url::form_urlencoded::byte_serialize(key.as_bytes()));
        out.push('=');
        if (placeholder(&value) && !value.chars().any(char::is_control))
            || (matches!(key.as_ref(), "page" | "limit" | "offset")
                && value.bytes().all(|c| c.is_ascii_digit()))
        {
            out.push_str(&value);
        } else if sensitive(&key) {
            out.push_str("{{secret}}");
        } else {
            out.push_str("{{value}}");
        }
    }
    Ok(out)
}

fn header_value(row: &Pair) -> &str {
    let value = row.value.trim();
    if placeholder(value) {
        return value;
    }
    if sensitive(&row.key) {
        return match value.split_whitespace().next() {
            Some("Bearer") => "Bearer {{token}}",
            Some("Basic") => "Basic {{credentials}}",
            _ => "{{secret}}",
        };
    }
    if matches!(
        row.key.to_ascii_lowercase().as_str(),
        "accept" | "content-type"
    ) && value.contains('/')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"*/.+-".contains(&b))
    {
        return value;
    }
    "{{value}}"
}

pub fn curl(request: &Request, _variables: &[Pair]) -> Result<String, String> {
    request.validate()?;
    let url = address(&request.url)?;
    let mut lines = vec![
        "curl --disable --globoff --proto '=http,https'".to_owned(),
        if request.method == "HEAD" {
            "--head".into()
        } else {
            format!("--request {}", shell_word(&request.method))
        },
        format!("--url {}", shell_word(&url)),
    ];
    for row in request.headers.iter().filter(|row| row.enabled) {
        if row.key.is_empty() && row.value.is_empty() {
            continue;
        }
        // A header beginning with @ would instruct curl to read a local file.
        if !token(&row.key) || row.value.chars().any(char::is_control) {
            return Err("Use literal HTTP header names and single-line values to export.".into());
        }
        let field = format!("{}: {}", row.key, header_value(row));
        lines.push(format!("--header {}", shell_word(&field)));
    }
    match request.settings.http_version.as_str() {
        "HTTP/1.1" => lines.push("--http1.1".into()),
        "HTTP/2" => lines.push("--http2".into()),
        _ => {}
    }
    lines.push(format!(
        "--max-time {}",
        request.settings.timeout_ms as f64 / 1000.0
    ));
    if !request.body.is_empty() && request.method != "HEAD" {
        lines.push("--data-raw '{{body}}'".into());
    }
    let snippet = lines.join(" \\\n  ");
    if secret_in(snippet.as_bytes()).is_some() {
        return Err("Remove sensitive values before exporting.".into());
    }
    Ok(snippet)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_templates_quotes_apostrophes_and_omits_private_values() {
        let pair = |key: &str| Pair {
            key: key.into(),
            value: "private".into(),
            description: String::new(),
            enabled: true,
        };
        let request: Request = serde_json::from_value(serde_json::json!({
            "id":"r","name":"Add","method":"POST","description":"","folder":"",
            "url":"{{base}}/O'Brien?api%5Fkey=private&limit=10#private",
            "headers":[pair("Authorization"),pair("Cookie"),pair("X-Custom")],
            "body":"private","settings":super::super::Settings::default()
        }))
        .unwrap();
        let text = curl(&request, &[pair("base")]).unwrap();
        assert!(text.contains(r"O'\''Brien?api_key={{secret}}&limit=10"));
        assert!(text.contains("--data-raw '{{body}}'"));
        assert!(!text.contains("private"));
    }
}
