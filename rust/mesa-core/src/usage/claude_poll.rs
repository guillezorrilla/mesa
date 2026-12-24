//! Claude Code's Plan limits asked of Anthropic with Claude Code's own login (ADR-0038,
//! docs/spikes/usage-polling.md): the access token read from the Keychain item Claude Code keeps
//! (else its credentials file), held in memory for one `GET /api/oauth/usage`, sent to curl on
//! stdin, never sent on to a redirect's host, and never written, logged or put in an error.

use serde_json::{Value, json};

use crate::usage::limits::reading::{NoReading, limit};

const SECURITY: &str = "/usr/bin/security";
const SERVICE: &str = "Claude Code-credentials";
const URL: &str = "https://api.anthropic.com/api/oauth/usage";
/// How long the request may take.
const REQUEST_S: u64 = 10;

/// Claude Code's Keychain account: the login name, or `claude-code-user` when it has other
/// characters (orca's `getKeychainUser`).
fn account() -> String {
    let user = std::env::var("USER").unwrap_or_default();
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    if !user.is_empty() && user.chars().all(plain) {
        user
    } else {
        "claude-code-user".into()
    }
}

/// The access token in Claude Code's login JSON.
fn token_in(text: &str) -> Option<String> {
    let login: Value = serde_json::from_str(text.trim()).ok()?;
    let token = login["claudeAiOauth"]["accessToken"].as_str()?;
    (!token.is_empty()).then(|| token.to_owned())
}

/// When Claude Code last wrote its sign-in, which is not read for it.
pub fn signed_in_at() -> Option<i64> {
    let args = ["find-generic-password", "-s", SERVICE, "-a", &account()];
    let item = crate::shared::process::run(SECURITY, &args, 10).filter(|r| r.ok);
    let item = item.and_then(|r| changed_at(&r.stdout));
    item.max(crate::sessions::native::history::mtime_ms(
        std::path::Path::new(&credentials()),
    ))
}

/// When a Keychain item changed, of what `security` prints: `"mdat"<timedate>=0x32..  "20260102030405Z\000"`.
fn changed_at(item: &str) -> Option<i64> {
    let line = item.lines().find(|l| l.trim().starts_with("\"mdat\""))?;
    let at = line.split('"').find_map(|part| part.split_once('Z'))?.0;
    let part = |from: usize, to: usize| at.get(from..to);
    crate::shared::formats::schema::iso_ms(&format!(
        "{}-{}-{}T{}:{}:{}.000Z",
        part(0, 4)?,
        part(4, 6)?,
        part(6, 8)?,
        part(8, 10)?,
        part(10, 12)?,
        part(12, 14)?
    ))
}

/// Claude Code's credentials file, which it has where there is no Keychain.
fn credentials() -> String {
    let dir = std::env::var("CLAUDE_CONFIG_DIR")
        .ok()
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| format!("{}/.claude", std::env::var("HOME").unwrap_or_default()));
    format!("{dir}/.credentials.json")
}

/// Claude Code's access token: its Keychain item through /usr/bin/security (the program Claude
/// Code writes it with, so no prompt), else `.credentials.json` in its config folder.
fn token() -> Option<String> {
    let account = account();
    let args = ["find-generic-password", "-s", SERVICE, "-a", &account, "-w"];
    if let Some(found) = crate::shared::process::run(SECURITY, &args, 10).filter(|r| r.ok)
        && let Some(token) = token_in(&found.stdout)
    {
        return Some(token);
    }
    token_in(&std::fs::read_to_string(credentials()).ok()?)
}

/// A window `{utilization, resets_at}` as a limit.
fn window_limit(label: &str, kind: &str, model: Option<&str>, window: &Value) -> Option<Value> {
    let percent = window["utilization"]
        .as_f64()
        .or(window["used_percentage"].as_f64())?;
    let resets = match &window["resets_at"] {
        Value::String(at) => crate::shared::formats::schema::iso_offset_ms(at),
        // Seconds before 2286, else milliseconds (orca's reading).
        Value::Number(n) => n.as_f64().map(|n| {
            if n > 1e10 {
                n as i64
            } else {
                (n * 1000.0) as i64
            }
        }),
        _ => None,
    };
    // Anthropic's fraction of a second differs on every read; the minute is the window's own,
    // and the limit notice is keyed by it.
    let resets = resets.map(|at| (at + 30_000).div_euclid(60_000) * 60_000);
    Some(limit(label, kind, model, percent.clamp(0.0, 100.0), resets))
}

/// The reading in Anthropic's usage answer: the session and week, each model's week (by its key
/// or a `weekly_scoped` entry of `limits`), and extra usage while it is on; none without a window.
pub fn reading(answer: &Value) -> Option<Value> {
    let mut limits: Vec<Value> = [
        ("Current session", "5h", "five_hour"),
        ("Current week (all models)", "weekly", "seven_day"),
    ]
    .into_iter()
    .filter_map(|(label, kind, key)| window_limit(label, kind, None, &answer[key]))
    .collect();
    let mut models: Vec<(String, &Value)> = [
        ("Opus", "seven_day_opus"),
        ("Sonnet", "seven_day_sonnet"),
        ("Fable", "seven_day_fable"),
    ]
    .into_iter()
    .map(|(model, key)| (model.to_owned(), &answer[key]))
    .collect();
    for scoped in answer["limits"].as_array().into_iter().flatten() {
        let name = scoped["scope"]["model"]["display_name"]
            .as_str()
            .map(str::trim);
        if scoped["kind"] == "weekly_scoped"
            && let Some(name) = name.filter(|n| !n.is_empty())
        {
            models.retain(|(m, _)| !m.eq_ignore_ascii_case(name));
            models.push((name.to_owned(), scoped));
        }
    }
    for (model, window) in &models {
        let window = match window.get("percent") {
            Some(p) => &json!({"utilization": p, "resets_at": window["resets_at"]}),
            None => *window,
        };
        let label = format!("Current week ({model})");
        limits.extend(window_limit(&label, "weekly-model", Some(model), window));
    }
    // Overage credits: `spend` now, `extra_usage` on older answers.
    let spend = &answer["spend"];
    let extra = &answer["extra_usage"];
    if spend["enabled"] == true {
        let window = json!({"utilization": spend["percent"]});
        limits.extend(window_limit("Extra usage", "extra-usage", None, &window));
    } else if extra["is_enabled"] == true {
        limits.extend(window_limit("Extra usage", "extra-usage", None, extra));
    }
    (!limits.is_empty()).then(|| json!({"limits": limits}))
}

/// One read now: Claude Code's limits, or why there are none (a 401 or 403 is `not-signed-in`).
pub fn read() -> Result<Value, NoReading> {
    crate::profile::managed::rules::on("usage.polling.claude")
        .map_err(|refused| ("unavailable", refused.message))?;
    let token = token().ok_or(("not-signed-in", "Not signed in".to_owned()))?;
    let auth = format!("Bearer {token}");
    let headers = [
        ("Authorization", auth.as_str()),
        ("anthropic-beta", "oauth-2025-04-20"),
        ("User-Agent", "claude-code/2.1.0"),
    ];
    let answered = crate::shared::net::http::get_no_redirect(URL, &headers, REQUEST_S)
        .ok_or(("unavailable", "curl did not start".to_owned()))?
        .map_err(|e| ("unavailable", format!("Anthropic did not answer ({e})")))?;
    match answered.status {
        401 | 403 => return Err(("not-signed-in", "Not signed in".into())),
        429 => return Err(("unavailable", "Anthropic asked Mesa to wait (429)".into())),
        s if !answered.ok() => return Err(("unavailable", format!("Anthropic answered {s}"))),
        _ => {}
    }
    let answer = answered.json().flatten().unwrap_or_default();
    reading(&answer).ok_or(("no-data", "Anthropic's answer named no limit".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_reads_as_session_week_model_weeks_and_extra_usage() {
        let answer = json!({
            "five_hour": {"utilization": 42.0, "resets_at": "2099-01-01T04:59:59.982292+00:00"},
            "seven_day": {"utilization": 17, "resets_at": 4_070_908_800_i64},
            "seven_day_opus": {"utilization": 3},
            "seven_day_sonnet": null,
            "limits": [{"kind": "weekly_scoped", "percent": 61, "scope": {"model": {"display_name": "Lantern"}}}],
            "extra_usage": {"is_enabled": true, "utilization": 12.5}
        });
        assert_eq!(
            reading(&answer).unwrap()["limits"],
            json!([
                {"label": "Current session", "kind": "5h", "percent": 42, "resets": "2099-01-01T05:00:00.000Z"},
                {"label": "Current week (all models)", "kind": "weekly", "percent": 17, "resets": "2099-01-01T00:00:00.000Z"},
                {"label": "Current week (Opus)", "kind": "weekly-model", "model": "Opus", "percent": 3},
                {"label": "Current week (Lantern)", "kind": "weekly-model", "model": "Lantern", "percent": 61},
                {"label": "Extra usage", "kind": "extra-usage", "percent": 12.5}
            ])
        );
        assert!(
            reading(&json!({"extra_usage": {"is_enabled": false, "utilization": 3}})).is_none()
        );
        let spend = json!({"spend": {"enabled": true, "used": 500, "limit": 2000, "percent": 25}});
        assert_eq!(
            reading(&spend).unwrap()["limits"],
            json!([{"label": "Extra usage", "kind": "extra-usage", "percent": 25}])
        );
        assert_eq!(
            token_in(r#"{"claudeAiOauth":{"accessToken":"tok"}}"#).as_deref(),
            Some("tok")
        );
        assert!(token_in(r#"{"claudeAiOauth":{"accessToken":""}}"#).is_none());
    }
}
