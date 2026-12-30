//! Parse one copied cURL request as data. Never run a shell, read a file or resolve a variable.
use super::{Import, Settings, postman, warn};
use crate::api::{Auth, model::token, store::credential_header};
use serde_json::{Value, json};

const INVALID: &str =
    "Paste one cURL request with an HTTP or HTTPS URL and complete quoted values.";
const FILE: &str = "Replace file references with inline values before importing cURL.";
const OPTION: &str = "Unsupported cURL option. Use one URL, method, headers and an inline body.";

fn seconds(raw: &str) -> Result<u64, String> {
    let value = raw.parse::<f64>().map_err(|_| INVALID)?;
    if !(0.001..=120.0).contains(&value) {
        return Err("Choose a cURL timeout between 0.001 and 120 seconds.".into());
    }
    Ok((value * 1000.0).round() as u64)
}

fn header(raw: &str) -> Result<Value, String> {
    if raw.starts_with('@') {
        return Err(FILE.into());
    }
    let (key, value) = raw
        .split_once(':')
        .or_else(|| raw.strip_suffix(';').map(|k| (k, "")))
        .ok_or(INVALID)?;
    if !token(key) || value.contains(['\r', '\n']) {
        return Err(INVALID.into());
    }
    Ok(json!({"key":key,"value":value.trim()}))
}

pub(super) fn parse(input: &str) -> Result<Import, String> {
    if input.contains(['\0', '\x60']) || input.contains("$(") || input.contains("\x24{") {
        return Err("Remove shell expansions before importing cURL.".into());
    }
    // A continuation between flags would otherwise become an empty positional URL.
    let source = input.replace("\\\r\n", "").replace("\\\n", "");
    let mut lexer = shlex::Shlex::new(&source);
    let words: Vec<_> = lexer.by_ref().take(2049).collect();
    if lexer.had_error || words.len() > 2048 || words.first().is_none_or(|w| w != "curl") {
        return Err(INVALID.into());
    }
    let mut args = words[1..].iter().map(String::as_str);
    let mut url = None;
    let mut method = None;
    let mut headers = vec![];
    let mut data = vec![];
    let mut json_body = false;
    let mut settings = Settings::default();
    let mut auth = None;
    while let Some(arg) = args.next() {
        let (flag, attached) = if arg.starts_with("--") {
            arg.split_once('=')
                .map_or((arg, None), |(k, v)| (k, Some(v)))
        } else if arg.len() > 2
            && ["-X", "-H", "-d", "-u", "-m"]
                .iter()
                .any(|p| arg.starts_with(p))
        {
            (&arg[..2], Some(&arg[2..]))
        } else {
            (arg, None)
        };
        let mut value = || attached.or_else(|| args.next()).ok_or(INVALID);
        match flag {
            "-X" | "--request" => method = Some(value()?),
            "-H" | "--header" => headers.push(header(value()?)?),
            "-u" | "--user" | "--oauth2-bearer" => {
                value()?;
                auth = Some(if flag == "--oauth2-bearer" {
                    "bearer"
                } else {
                    "basic"
                });
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--json" => {
                let part = value()?;
                if flag != "--data-raw" && part.starts_with('@') {
                    return Err(FILE.into());
                }
                if !data.is_empty() && (json_body || flag == "--json") {
                    return Err("Use a single inline JSON body.".into());
                }
                json_body = flag == "--json";
                data.push(part);
            }
            "--proto" if value()? == "=http,https" => {}
            "-m" | "--max-time" => settings.timeout_ms = seconds(value()?)?,
            "--connect-timeout" => settings.connect_ms = Some(seconds(value()?)?),
            "--url" if url.is_none() => url = Some(value()?),
            _ if attached.is_some() => return Err(OPTION.into()),
            "-I" | "--head" => method = Some("HEAD"),
            "-L" | "--location" => settings.follow_redirects = true,
            "--compressed" => settings.compression = true,
            "--http1.1" => settings.http_version = "HTTP/1.1".into(),
            "--http2" => settings.http_version = "HTTP/2".into(),
            "-s" | "-S" | "-sS" | "--silent" | "--show-error" | "--globoff" | "--disable" => {}
            _ if arg.starts_with('-') => return Err(OPTION.into()),
            _ if url.is_none() => url = Some(arg),
            _ => return Err(INVALID.into()),
        }
    }
    let url = url.ok_or(INVALID)?;
    if url.chars().any(char::is_whitespace)
        || !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("{{"))
    {
        return Err(INVALID.into());
    }
    let method = method.unwrap_or(if data.is_empty() { "GET" } else { "POST" });
    if !token(method) || method.len() > 64 {
        return Err(INVALID.into());
    }
    let mut request = json!({"url":url, "method":method});
    if let Some(kind) = auth {
        request["auth"] = json!({"type":kind});
    }
    if !data.is_empty() {
        let mime = if json_body {
            "application/json"
        } else {
            "application/x-www-form-urlencoded"
        };
        for key in ["Content-Type", "Accept"] {
            if (key == "Content-Type" || json_body)
                && !headers.iter().any(|h| {
                    h["key"]
                        .as_str()
                        .is_some_and(|k| k.eq_ignore_ascii_case(key))
                })
            {
                headers.push(json!({"key":key,"value":mime}));
            }
        }
        request["body"] = json!({"mode":"raw","raw":data.join("&")});
    }
    request["header"] = Value::Array(headers);
    // Use the same URL, credential, body and header rules as a Postman preview.
    let doc = json!({"info":{"name":"cURL import"},"item":[{"name":"Imported request","request":request}]});
    let mut result = Import::default();
    let mut collection = postman::collection(&doc, &mut result.warnings, &mut result.unsupported)?;
    let row = collection.requests.first_mut().ok_or(INVALID)?;
    if row
        .headers
        .iter()
        .any(|h| !h.enabled && credential_header(&h.key, &h.description))
    {
        row.auth = Some(Auth::Blocked);
        warn(
            &mut result.warnings,
            "Choose authorization before sending this request.",
        );
    }
    row.settings = settings;
    result.collections.push(collection);
    Ok(result)
}
