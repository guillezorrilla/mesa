//! Google's REST APIs, called with the access token the person's gcloud prints (logs/gcloud.ts
//! `accessToken`, `googleGet`), over shared/net/http.rs; the token is never kept past the call.

use serde_json::{Value, json};

use crate::logs::cloud::gcloud::Error;

/// `accessToken`: a short-lived token, as `gcloud auth print-access-token` prints it, trimmed.
pub fn access_token() -> Result<String, Error> {
    let out = crate::logs::cloud::gcloud::gcloud("any project", &["auth", "print-access-token"])?;
    Ok(crate::shared::formats::schema::js_trim(&out).to_owned())
}

/// `googleGet`: `url`'s JSON answer for `project`, with `token` or a fresh one; an answer
/// that is no JSON fails as `response.json()` throws (internal).
pub fn get(project: &str, url: &str, token: Option<&str>) -> Result<Value, Error> {
    let bearer = match token {
        Some(token) => token.to_owned(),
        None => access_token()?,
    };
    let auth = format!("Bearer {bearer}");
    let response = crate::shared::net::http::request("GET", url, &[("Authorization", &auth)], None)
        .unwrap_or_else(|| Err(crate::shared::net::http::FETCH_FAILED.to_owned()))
        .map_err(|message| ("internal", message, None))?;
    if !response.ok() {
        let host = url
            .strip_prefix("https://")
            .unwrap_or(url)
            .split(['/', '?'])
            .next()
            .unwrap_or_default()
            .to_lowercase();
        let code = if response.status == 403 {
            "invalid_config"
        } else {
            "internal"
        };
        let message = format!("{host} answered HTTP {} for {project}", response.status);
        return Err((code, message, Some(json!({"status": response.status}))));
    }
    response.json().flatten().ok_or_else(|| {
        let message = "Unexpected token in JSON: the answer is no JSON".to_owned();
        ("internal", message, None)
    })
}

/// `new URLSearchParams(pairs).toString()`.
pub fn search_params(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| {
            format!(
                "{}={}",
                crate::shared::net::http::form_encode(k),
                crate::shared::net::http::form_encode(v)
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// JS `Number(value ?? 0)` of a count Google sends (a number, or digits as int64 comes);
/// `None` for NaN, where what core makes of it is the original's.
pub fn count(value: Option<&Value>) -> Option<f64> {
    let n = crate::shared::formats::js_json::number_value(value.unwrap_or(&Value::Null));
    (!n.is_nan()).then_some(n)
}
