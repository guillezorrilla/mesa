//! Slack's Web API: one method called with one token.

use serde_json::Value;

/// How long a call may take. Under the listener's WOKE_MS, so a slow call never reads as a sleep.
const SECONDS: u64 = 15;
/// No answer came: offline, or past SECONDS.
pub(crate) const UNREACHABLE: &str = "unreachable";
pub(crate) const RATE_LIMITED: &str = "ratelimited";
/// The company's rules let nothing be asked of Slack.
pub(crate) const TURNED_OFF: &str = "managed_blocked";
/// Slack's codes for a token that no longer works, which no retry mends.
const REFUSED_TOKEN: &[&str] = &[
    "account_inactive",
    "invalid_auth",
    "missing_scope",
    "no_permission",
    "not_allowed_token_type",
    "not_authed",
    "token_expired",
    "token_revoked",
];

/// Why a call gave nothing: Slack's error code, and the seconds it asks to wait.
#[derive(Debug)]
pub(crate) struct Refused {
    pub code: String,
    pub wait: Option<u64>,
}

impl Refused {
    pub fn new(code: impl Into<String>) -> Refused {
        let code = code.into();
        Refused { code, wait: None }
    }

    /// Whether the token is at fault, so it must be given again.
    pub fn token(&self) -> bool {
        refuses_token(&self.code)
    }
}

pub(crate) fn refuses_token(code: &str) -> bool {
    REFUSED_TOKEN.contains(&code)
}

/// `method` called with `token`. Its arguments go as a form, which every method reads; not all read
/// JSON.
pub(crate) fn call(method: &str, token: &str, args: &[(&str, &str)]) -> Result<Value, Refused> {
    if crate::profile::managed::rules::on("slack.enabled").is_err() {
        return Err(Refused::new(TURNED_OFF));
    }
    let form: Vec<String> = args
        .iter()
        .map(|(key, value)| format!("{key}={}", crate::shared::net::http::form_encode(value)))
        .collect();
    let bearer = format!("Bearer {token}");
    let headers = [
        ("authorization", bearer.as_str()),
        ("content-type", "application/x-www-form-urlencoded"),
    ];
    let url = format!("https://slack.com/api/{method}");
    let sent = crate::shared::net::http::request_within(
        "POST",
        &url,
        &headers,
        Some(&form.join("&")),
        Some(SECONDS),
    );
    let Some(Ok(response)) = sent else {
        return Err(Refused::new(UNREACHABLE));
    };
    if response.status == 429 {
        let wait = response.header("retry-after").and_then(|s| s.parse().ok());
        return Err(Refused {
            code: RATE_LIMITED.into(),
            wait,
        });
    }
    let Some(answer) = response.json().flatten().filter(Value::is_object) else {
        return Err(Refused::new(format!("http_{}", response.status)));
    };
    if answer["ok"] == true {
        return Ok(answer);
    }
    // Only a code goes on: this is said to people and kept in files.
    let code = answer["error"].as_str().filter(|code| {
        code.len() <= 60
            && code
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    });
    Err(Refused::new(code.unwrap_or("unknown_error")))
}
