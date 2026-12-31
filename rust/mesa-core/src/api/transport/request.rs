//! Resolve templates once and serialize each hop as curl configuration on stdin.
use super::upload::{Selection, Upload};
use super::{MAX_HEADERS, MAX_RESPONSE, Pair, Request, endpoint};
use crate::api::{Mode, model::token};
use crate::shared::net::http;
use std::collections::HashMap;
use url::Url;

pub(super) const MAX_BODY: usize = 1 << 20;

fn bindings<'a>(variables: impl Iterator<Item = &'a Pair>) -> HashMap<&'a str, &'a str> {
    variables
        .filter(|p| p.enabled && !p.key.trim().is_empty())
        .map(|p| (p.key.trim(), p.value.as_str()))
        .collect()
}

// Captures can supply header values later, but names must be safe before a run starts.
pub(in crate::api) fn public_headers<'a>(
    rows: &[Pair],
    variables: impl Iterator<Item = &'a Pair>,
) -> bool {
    let vars = std::cell::LazyCell::new(|| bindings(variables));
    rows.iter().filter(|h| h.enabled).all(|h| {
        let safe = |name: &str| !crate::api::store::credential_header(name, &h.description);
        if h.key.contains("{{") {
            expand(&h.key, &vars, MAX_HEADERS, Field::Raw).is_ok_and(|name| safe(&name))
        } else {
            safe(&h.key)
        }
    })
}

pub(in crate::api) struct Resolved<'a> {
    pub url: Url,
    pub method: &'a str,
    pub body: String,
    pub(super) upload: Option<Upload>,
    pub(super) options: String,
    pub(in crate::api) private: Vec<String>,
    /// The query pairs a signature added to `url`, which a redirect may bring back.
    pub(super) signed: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
}

pub(super) fn query_credentials(url: &Url, private: &mut Vec<String>) {
    private.extend(
        url.query_pairs()
            .filter(|(k, _)| crate::api::sensitive(k))
            .map(|(_, v)| v.into_owned()),
    );
}

impl<'a> Resolved<'a> {
    pub fn new(
        request: &'a Request,
        variables: &[Pair],
        files: &[Selection],
    ) -> Result<Self, String> {
        let vars = bindings(variables.iter());
        let raw = expand(&request.url, &vars, MAX_HEADERS, Field::Url)?;
        let schemes = request.client.as_ref().map_or(&[][..], |c| c.schemes(&raw));
        let url = if !schemes.is_empty() {
            Url::parse(&raw)
                .ok()
                .filter(|url| {
                    schemes.contains(&url.scheme())
                        && (url.has_host() || matches!(url.scheme(), "stdio" | "sqlite" | "csv"))
                        && url.username().is_empty()
                        && url.password().is_none()
                        && url.fragment().is_none()
                        && !raw.chars().any(char::is_control)
                        && !raw.contains('\\')
                })
                .ok_or_else(|| {
                    format!(
                        "Use {}: with an address and no credentials or fragment.",
                        schemes.join(": or ")
                    )
                })?
        } else {
            endpoint(&raw, None)?
        };
        let method = request.method.as_str();
        if method.len() > 128 || method.eq_ignore_ascii_case("CONNECT") {
            return Err("Unsupported HTTP method.".into());
        }
        let mut fields = Vec::new();
        let draft = request.body_draft.as_ref().filter(|d| d.is_upload());
        let (mut config, body_type, mut private) = headers(
            &request.headers,
            &vars,
            request.auth.as_ref(),
            draft.map(|d| &d.mode),
            &mut fields,
        )?;
        query_credentials(&url, &mut private);
        // A private variable can appear under an ordinary field name.
        let templates = [&request.url, &request.body].into_iter().chain(
            request
                .headers
                .iter()
                .filter(|h| h.enabled)
                .flat_map(|h| [&h.key, &h.value]),
        );
        let mut used = std::collections::HashSet::new();
        for field in templates {
            for part in field.split("{{").skip(1) {
                if let Some((name, _)) = part.split_once("}}")
                    && used.insert(name.trim())
                    && crate::api::sensitive(name)
                    && let Some(value) = vars.get(name.trim())
                    && !value.is_empty()
                {
                    private.push((*value).to_owned());
                }
            }
        }
        let upload = if let Some(draft) = draft {
            if !request.body.is_empty() {
                return Err("Clear the raw body before sending an upload.".into());
            }
            Some(Upload::build(draft, files, &mut private, |text| {
                expand(text, &vars, MAX_BODY, Field::Raw)
            })?)
        } else {
            if !files.is_empty() {
                return Err("Remove files from this request.".into());
            }
            None
        };
        let body = expand(&request.body, &vars, MAX_BODY, body_type)?;
        if matches!(body_type, Field::Form) {
            private.extend(
                url::form_urlencoded::parse(body.as_bytes())
                    .filter(|(key, _)| crate::api::sensitive(key))
                    .map(|(_, value)| value.into_owned()),
            );
        }
        if body.trim_start().starts_with(['{', '[']) {
            super::exchange::redaction::credentials(&body, &mut private);
        }
        if method == "HEAD" && (!body.is_empty() || upload.is_some()) {
            return Err("Remove the body from the HEAD request.".into());
        }
        let settings = &request.settings;
        if !settings.verify_tls {
            config.push_str("insecure\n");
        }
        if let Some(ms) = settings.connect_ms {
            config.push_str(&format!(
                "connect-timeout = {}.{:03}\n",
                ms / 1000,
                ms % 1000
            ));
        }
        if let Some(version) = &settings.tls {
            config.push_str(&format!("tlsv{version}\ntls-max = {version}\n"));
        }
        if settings.compression {
            config.push_str("compressed\n");
        }
        if settings.no_cache
            && !request
                .headers
                .iter()
                .any(|h| h.enabled && h.key.eq_ignore_ascii_case("cache-control"))
        {
            config.push_str("header = \"Cache-Control: no-cache\"\n");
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
            upload,
            options: config,
            headers: fields,
            private,
            signed: vec![],
        })
    }

    /// Verify the peer against this CA alone.
    pub fn trust(&mut self, path: &str) -> Result<(), String> {
        let path = super::certificate_path(path)?;
        self.options
            .push_str(&format!("cacert = {}\n", http::quoted(path)));
        Ok(())
    }

    /// A header this client adds itself, from a value the peer gave.
    pub fn header(&mut self, key: &str, value: &str) -> Result<(), String> {
        if value.len() > 1024 || !value.bytes().all(|b| (0x20..0x7f).contains(&b)) {
            return Err("The peer gave an unusable header value.".into());
        }
        self.options.push_str(&format!(
            "header = {}\n",
            http::quoted(&format!("{key}: {value}"))
        ));
        Ok(())
    }

    // GraphQL adds variables after the request template has been expanded.
    pub fn set_json_body(&mut self, body: String) {
        super::exchange::redaction::credentials(&body, &mut self.private);
        self.body = body;
    }

    pub(super) fn remove_headers(&mut self, names: &[&str]) {
        self.options = self
            .options
            .lines()
            .filter(|line| {
                !line
                    .strip_prefix("header = \"")
                    .and_then(|h| h.split_once([':', ';']))
                    .is_some_and(|(key, _)| names.iter().any(|name| key.eq_ignore_ascii_case(name)))
            })
            .map(|line| format!("{line}\n"))
            .collect();
    }

    pub fn curl_input(&self, remaining: u64) -> String {
        let Self {
            url,
            method,
            body,
            options,
            ..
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
        input.push_str("write-out = \"%{stderr}%{time_namelookup} %{time_connect} %{time_appconnect} %{time_starttransfer} %{time_total} %{size_header}\"\n");
        if *method == "HEAD" {
            input.push_str("head\n");
        } else if !body.is_empty() {
            // data-raw treats a leading @ as text, never as a local filename.
            input.push_str(&format!("data-raw = {}\n", http::quoted(body)));
        }
        input
    }
}

#[derive(Clone, Copy, Debug)]
enum Field {
    Raw,
    Url,
    Form,
}

/// Postman's generated variables that need no word lists. Each use gets a new value.
pub(in crate::api) fn generated(name: &str) -> Option<String> {
    use crate::shared::state;
    match name {
        "$guid" | "$randomUUID" => state::uuid(),
        "$timestamp" => Some((state::now_ms() / 1000).to_string()),
        "$isoTimestamp" => Some(state::iso(state::now_ms())),
        "$randomInt" => {
            let bytes = crate::shared::random::bytes::<4>().ok()?;
            Some((u32::from_le_bytes(bytes) % 1001).to_string())
        }
        _ => None,
    }
}

// Expand once. A value that happens to contain a template is literal data.
fn expand(
    mut text: &str,
    vars: &HashMap<&str, &str>,
    limit: usize,
    mut field: Field,
) -> Result<String, String> {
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
        let made;
        let value = match vars.get(name.trim()) {
            Some(value) => *value,
            None => {
                made =
                    generated(name.trim()).ok_or("Define all request variables before sending.")?;
                &made
            }
        };
        // Keep the literal separators and existing escapes, encoding only inserted data.
        if matches!(field, Field::Url) && before.contains('?') {
            field = Field::Form;
        }
        if matches!(field, Field::Form) {
            if value.len() > limit {
                return Err("Resolved request field is too large.".into());
            }
            if value.contains('\0') {
                return Err("Request fields cannot contain NUL.".into());
            }
            append(&http::form_encode(value))?;
        } else if matches!(field, Field::Url) && name.trim().ends_with('+') {
            append(&crate::api::route::segments(value)?)?;
        } else {
            append(value)?;
            if matches!(field, Field::Url) && value.contains('?') {
                field = Field::Form;
            }
        }
        text = after;
    }
    append(text)?;
    if out.contains('\0') {
        return Err("Request fields cannot contain NUL.".into());
    }
    Ok(out)
}

fn headers(
    rows: &[Pair],
    vars: &HashMap<&str, &str>,
    auth: Option<&crate::api::Auth>,
    upload: Option<&Mode>,
    fields: &mut Vec<(String, String)>,
) -> Result<(String, Field, Vec<String>), String> {
    let mut private = vec![];
    let mut body_type = None;
    let mut lines = String::new();
    for (index, h) in rows.iter().enumerate().filter(|(_, h)| h.enabled) {
        if h.key.is_empty() && h.value.is_empty() {
            continue;
        }
        let key = expand(&h.key, vars, MAX_HEADERS, Field::Raw)?;
        if matches!(auth, Some(crate::api::Auth::Inherit))
            && index + 1 < rows.len()
            && (key.eq_ignore_ascii_case(&rows[rows.len() - 1].key)
                || key.eq_ignore_ascii_case("authorization")
                || key.eq_ignore_ascii_case("x-api-key"))
        {
            return Err("Remove conflicting authorization headers before inheriting.".into());
        }
        let value = expand(&h.value, vars, MAX_HEADERS, Field::Raw)?;
        if !token(&key) || value.chars().any(|c| c.is_control() && c != '\t') {
            return Err("Invalid HTTP header name or value.".into());
        }
        if matches!(
            key.to_ascii_lowercase().as_str(),
            "host" | "content-length" | "transfer-encoding"
        ) {
            return Err("Host, Content-Length and Transfer-Encoding are set automatically.".into());
        }
        if matches!(auth, Some(crate::api::Auth::Curl(_)))
            && (crate::api::store::authorization_header(&key, &h.description)
                || key.eq_ignore_ascii_case("x-amz-security-token"))
        {
            return Err("Remove conflicting authorization headers before sending.".into());
        }
        if key.eq_ignore_ascii_case("proxy-authorization") {
            return Err("Proxy credentials cannot be sent as request headers.".into());
        }
        if crate::api::store::credential_header(&key, &h.description) {
            if value.trim().is_empty()
                || matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "bearer" | "basic"
                )
                || value.contains("{{")
            {
                return Err("Supply the missing credential before sending.".into());
            }
            private.push(value.clone());
            if let Some((_, credential)) = value.split_once(' ') {
                private.push(credential.trim().to_owned());
            }
            if key.eq_ignore_ascii_case("cookie") {
                private.extend(
                    value
                        .split(';')
                        .filter_map(|c| c.split_once('=').map(|(_, v)| v.trim().to_owned())),
                );
            }
        }
        if key.eq_ignore_ascii_case("content-type") && upload.is_some() {
            if body_type.is_some() || value.trim().is_empty() {
                return Err("Use one nonempty Content-Type for this upload.".into());
            }
            if matches!(upload, Some(Mode::FormData)) {
                if !value.trim().eq_ignore_ascii_case("multipart/form-data") {
                    return Err(
                        "Remove the Content-Type header. Mesa sets the multipart boundary.".into(),
                    );
                }
                body_type = Some(Field::Raw);
                continue;
            }
        }
        if body_type.is_none() && key.eq_ignore_ascii_case("content-type") {
            let media = value.split(';').next().unwrap_or_default().trim();
            body_type = Some(
                if media.eq_ignore_ascii_case("application/x-www-form-urlencoded") {
                    Field::Form
                } else {
                    Field::Raw
                },
            );
        }
        // curl uses a trailing semicolon to send an explicitly empty value.
        let line = if value.is_empty() {
            format!("{key};")
        } else {
            format!("{key}: {value}")
        };
        lines.push_str(&format!("header = {}\n", http::quoted(&line)));
        fields.push((key, value));
        if lines.len() > MAX_HEADERS {
            return Err("Request headers are too large.".into());
        }
    }
    if matches!(upload, Some(Mode::Binary)) && body_type.is_none() {
        lines.push_str("header = \"Content-Type: application/octet-stream\"\n");
    }
    Ok((lines, body_type.unwrap_or(Field::Raw), private))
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
            headers(&rows, &vars, None, None, &mut vec![]).unwrap().0,
            "header = \"X-Test: {{literal}}\"\n"
        );
        assert!(expand("{{missing}}", &vars, MAX_BODY, Field::Raw).is_err());
        assert!(expand("{{value}}{{value}}", &vars, 12, Field::Raw).is_err());
        vars.insert("value", "a+b");
        assert!(expand("{{value}}", &vars, 4, Field::Form).is_err());
        vars.insert("value", "a\0b");
        assert!(expand("{{value}}", &vars, 12, Field::Form).is_err());
        vars.insert("key", "@file");
        vars.insert("value", "ok");
        assert!(headers(&rows, &vars, None, None, &mut vec![]).is_err());
        vars.insert("key", "X-Test");
        vars.insert("value", "secret\r\nExtra: value");
        assert!(
            !headers(&rows, &vars, None, None, &mut vec![])
                .unwrap_err()
                .contains("secret")
        );
    }
}
