//! Google's REST APIs, called with the access token the person's gcloud prints (logs/gcloud.ts
//! `accessToken`, `googleGet`), over http.rs; the token is never kept past the call.

use serde_json::{Value, json};

use crate::gcloud::Error;

/// `accessToken`: a short-lived token, as `gcloud auth print-access-token` prints it, trimmed.
pub fn access_token() -> Option<Result<String, Error>> {
    let out = crate::gcloud::gcloud("any project", &["auth", "print-access-token"])?;
    Some(out.map(|t| crate::schema::js_trim(&t).to_owned()))
}

/// `googleGet`: `url`'s JSON answer for `project`, with `token` or a fresh one; `None` where
/// the answer is no JSON (`response.json()` throws V8's own words).
pub fn get(project: &str, url: &str, token: Option<&str>) -> Option<Result<Value, Error>> {
    let bearer = match token {
        Some(token) => token.to_owned(),
        None => match access_token()? {
            Ok(token) => token,
            Err(e) => return Some(Err(e)),
        },
    };
    let auth = format!("Bearer {bearer}");
    let response = match crate::http::request("GET", url, &[("Authorization", &auth)], None)? {
        Ok(response) => response,
        Err(message) => return Some(Err(("internal", message, None))),
    };
    if !response.ok() {
        let host = url
            .strip_prefix("https://")?
            .split(['/', '?'])
            .next()?
            .to_lowercase();
        let code = if response.status == 403 {
            "invalid_config"
        } else {
            "internal"
        };
        let message = format!("{host} answered HTTP {} for {project}", response.status);
        return Some(Err((
            code,
            message,
            Some(json!({"status": response.status})),
        )));
    }
    Some(Ok(response.json()??))
}

/// `new URLSearchParams(pairs).toString()`.
pub fn search_params(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| {
            format!(
                "{}={}",
                crate::http::form_encode(k),
                crate::http::form_encode(v)
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// JS `Number(value ?? 0)` of a count Google sends (a number, or digits as int64 comes);
/// `None` for anything else, where Number's reading is the original's.
pub fn count(value: Option<&Value>) -> Option<f64> {
    match value {
        None | Some(Value::Null) => Some(0.0),
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::String(s)) => {
            let t = crate::schema::js_trim(s);
            let digits = t.strip_prefix('-').unwrap_or(t);
            if t.is_empty() {
                return Some(0.0);
            }
            (!digits.is_empty() && digits.len() <= 15 && digits.bytes().all(|b| b.is_ascii_digit()))
                .then(|| t.parse().ok())?
        }
        _ => None,
    }
}
