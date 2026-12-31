//! Shareable client templates. Never expand profile or send-only variable values here.
mod clients;
use super::{
    Mode, Pair, Request,
    model::token,
    sensitive,
    store::{credential_header, placeholder},
};
use crate::decisions::guardrail::patterns::secret_in;
use crate::shared::process::shell_word;
use serde::{Deserialize, Serialize};

fn address(raw: &str, notes: &mut Vec<&'static str>) -> Result<String, String> {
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
    if !raw.contains('?') {
        return Ok(out);
    }
    let mut bare = false;
    for (i, part) in query.split('&').enumerate() {
        out.push(if i == 0 { '?' } else { '&' });
        if part.is_empty() {
            continue;
        }
        let Some((name, original)) = part.split_once('=') else {
            bare = true;
            out.push_str("{{query}}");
            continue;
        };
        let (key, value) = url::form_urlencoded::parse(part.as_bytes())
            .next()
            .ok_or(invalid)?;
        // Classify decoded names, but preserve the spelling of encoded and repeated keys.
        if secret_in(key.as_bytes()).is_some() {
            return Err(invalid.into());
        }
        if name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.~%+*".contains(&b))
        {
            out.push_str(name);
        } else {
            out.extend(url::form_urlencoded::byte_serialize(key.as_bytes()));
        }
        out.push('=');
        if value.is_empty()
            || (placeholder(&value)
                && !value.chars().any(char::is_control)
                && secret_in(value.as_bytes()).is_none())
            || (matches!(key.as_ref(), "page" | "limit" | "offset")
                && value.bytes().all(|c| c.is_ascii_digit()))
        {
            out.push_str(original);
        } else if sensitive(&key) {
            out.push_str("{{secret}}");
        } else {
            out.push_str("{{value}}");
        }
    }
    if bare {
        notes.push("Replace each {{query}} with the original field that had no equals sign.");
    }
    Ok(out)
}

pub(super) fn header_value(row: &Pair) -> &str {
    let value = row.value.trim();
    if value.is_empty() || placeholder(value) {
        return value;
    }
    if credential_header(&row.key, &row.description) {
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

#[derive(Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Language {
    #[default]
    Curl,
    Fetch,
    Python,
    Swift,
    Http,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    pub(super) request: Request,
    #[serde(default)]
    pub(super) authorization: super::Authorization,
    #[serde(rename = "variables", default)]
    _variables: Vec<Pair>,
    #[serde(default)]
    language: Language,
}

#[derive(Serialize)]
pub(super) struct Export {
    pub snippet: String,
    notes: Vec<&'static str>,
}

struct Template<'a> {
    method: &'a str,
    url: String,
    headers: Vec<(&'a str, &'a str)>,
    body: bool,
}

pub(super) fn render(input: Input) -> Result<Export, String> {
    render_request(&input.request, input.language)
}

pub(super) fn example(request: &Request) -> Result<String, String> {
    Ok(render_request(request, Language::Curl)?.snippet)
}

fn render_request(request: &Request, language: Language) -> Result<Export, String> {
    request.validate()?;
    let method = request.method.as_str();
    if method.len() > 128 || method.eq_ignore_ascii_case("CONNECT") {
        return Err("Unsupported HTTP method.".into());
    }
    let mut notes = vec![];
    let url = address(&request.url, &mut notes)?;
    let mut headers = vec![];
    if matches!(request.auth, Some(super::Auth::Curl(_))) {
        notes.push("Configure authentication in your client. One-time credentials are omitted.");
    }
    let mut unique = std::collections::HashSet::new();
    for row in request.headers.iter().filter(|row| row.enabled) {
        if row.key.is_empty() && row.value.is_empty() {
            continue;
        }
        // A header beginning with @ would instruct curl to read a local file.
        if !token(&row.key) || row.value.chars().any(char::is_control) {
            return Err("Use literal HTTP header names and single-line values to export.".into());
        }
        unique.insert(row.key.to_ascii_lowercase());
        headers.push((row.key.as_str(), header_value(row)));
    }
    let file = request
        .body_draft
        .as_ref()
        .filter(|draft| draft.is_upload());
    if file.is_some_and(|draft| matches!(draft.mode, Mode::Binary))
        && unique.insert("content-type".into())
    {
        headers.push(("Content-Type", "application/octet-stream"));
    }
    if request.settings.no_cache && unique.insert("cache-control".into()) {
        headers.push(("Cache-Control", "no-cache"));
    }
    if unique.len() < headers.len() && language == Language::Python {
        notes.push("Requests keeps only the last value of repeated headers.");
    }
    let settings = &request.settings;
    if settings.follow_redirects || !settings.verify_tls || settings.tls.is_some() {
        notes.push("Redirect and TLS overrides are omitted.");
    }
    if settings.proxy
        || settings.private_ca
        || settings.client_cert
        || settings.unix_socket
        || settings.cookies
    {
        notes.push("Configure proxy, socket, certificates and cookies separately in your client.");
    }
    if language != Language::Curl && settings.compression {
        notes.push("The client controls response compression.");
    }
    if request.requires_script || !request.runner_hooks.empty() {
        notes.push("Scripts and collection hooks are omitted.");
    }
    let body = !request.body.is_empty() && method != "HEAD";
    if !request.body.is_empty() && !body {
        notes.push("HEAD omits the body.");
    }
    if file.is_some() && (language != Language::Curl || method == "HEAD") {
        return Err(
            "Choose cURL and a method other than HEAD for multipart or file export.".into(),
        );
    }
    if body || file.is_some() {
        notes.push("Replace body and file placeholders locally.");
    }
    let template = Template {
        method,
        url,
        headers,
        body,
    };
    let snippet = if language == Language::Curl {
        curl(request, template)?
    } else {
        notes.push("Client defaults apply for protocol, timeouts and redirects.");
        clients::render(template, language, &mut notes)?
    };
    if secret_in(snippet.as_bytes()).is_some() {
        return Err("Remove sensitive values before exporting.".into());
    }
    Ok(Export { snippet, notes })
}

fn curl(request: &Request, template: Template) -> Result<String, String> {
    let mut lines = vec![
        "curl --disable --globoff --proto '=http,https'".to_owned(),
        if template.method == "HEAD" {
            "--head".into()
        } else {
            format!("--request {}", shell_word(template.method))
        },
        format!("--url {}", shell_word(&template.url)),
    ];
    for (key, value) in template.headers {
        let field = if value.is_empty() {
            format!("{key};")
        } else {
            format!("{key}: {value}")
        };
        lines.push(format!("--header {}", shell_word(&field)));
    }
    if request.settings.compression {
        lines.push("--compressed".into());
    }
    if let Some(ms) = request.settings.connect_ms {
        lines.push(format!("--connect-timeout {}", ms as f64 / 1000.0));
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
    if let Some(draft) = request
        .body_draft
        .as_ref()
        .filter(|draft| draft.is_upload())
    {
        if matches!(draft.mode, Mode::Binary) {
            lines.push("--data-binary '@<FILE>'".into());
        } else {
            let mut parts = draft
                .multipart
                .iter()
                .flatten()
                .filter(|p| p.enabled)
                .peekable();
            if parts.peek().is_none() {
                return Err("Enable a form-data field.".into());
            }
            for part in parts {
                if !token(&part.key) {
                    return Err("Use literal field names for multipart export.".into());
                }
                let (flag, value) = if part.file == Some(true) {
                    ("--form", "@<FILE>")
                } else {
                    ("--form-string", "{{value}}")
                };
                lines.push(format!(
                    "{flag} {}",
                    shell_word(&format!("{}={value}", part.key))
                ));
            }
        }
    } else if template.body {
        lines.push("--data-raw '{{body}}'".into());
    }
    Ok(lines.join(" \\\n  "))
}

#[cfg(test)]
mod tests;
