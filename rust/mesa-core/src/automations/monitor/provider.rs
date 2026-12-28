//! Fixed status endpoints. Only the profile secret can name a Jenkins controller.
use crate::shared::text::js_regex::JsRegex;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::LazyLock};

use crate::shared::{
    formats::{base64url, schema::iso_offset_ms},
    hash::sha256,
    keychain,
    local_time::day_number,
    net::http,
};

pub(super) struct Status {
    pub identity: String,
    pub problem: bool,
    pub summary: String,
}

pub(super) type Reading = Result<Status, &'static str>;

// The setup form uses the same scope grammar before it offers scheduler installation.
static SCOPES: LazyLock<HashMap<String, JsRegex>> = LazyLock::new(|| {
    let config: Value = serde_json::from_str(include_str!(
        "../../../../../packages/core/src/automations/statusScopes.json"
    ))
    .expect("status scopes");
    let segment = config["segment"].as_str().expect("scope segment");
    config["paths"]
        .as_object()
        .expect("scope paths")
        .iter()
        .map(|(source, path)| {
            let pattern = path
                .as_str()
                .expect("scope pattern")
                .replace("SEGMENT", segment);
            (source.clone(), JsRegex::new(&pattern, ""))
        })
        .collect()
});

pub(crate) fn supported(row: &Value) -> bool {
    let (Some(source), Some(scope)) = (row["source"].as_str(), row["scope"].as_str()) else {
        return false;
    };
    row.get("channel").is_none()
        && SCOPES
            .get(source)
            .is_some_and(|pattern| pattern.test(scope))
}

const AUTH: &str = "check the scoped monitor credential";
const INVALID: &str = "incomplete or invalid provider response";

pub(super) fn read(profile: &str, account: &str, row: &Value, now: i64) -> Reading {
    let secret = keychain::get(&format!("mesa.{profile}.monitors"), account)
        .and_then(Result::ok)
        .flatten()
        .ok_or(AUTH)?;
    let scope = row["scope"].as_str().ok_or(INVALID)?;
    let parts: Vec<_> = scope.split('/').collect();
    let (url, authorization) = match row["source"].as_str() {
        Some("Jenkins") => {
            let config: Value = serde_json::from_str(&secret).map_err(|_| AUTH)?;
            let base = config["base"].as_str().ok_or(AUTH)?.trim_end_matches('/');
            let controller = url::Url::parse(base).map_err(|_| AUTH)?;
            if controller.scheme() != "https"
                || controller.host_str().is_none()
                || !controller.username().is_empty()
                || controller.password().is_some()
                || controller.query().is_some()
                || controller.fragment().is_some()
                || base.contains(['[', ']', '{', '}'])
            {
                return Err(AUTH);
            }
            let user = config["user"]
                .as_str()
                .filter(|s| !s.is_empty() && !s.contains(':'))
                .ok_or(AUTH)?;
            let token = config["token"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or(AUTH)?;
            let encoded = base64url::standard(format!("{user}:{token}").as_bytes());
            let job = scope.replace('/', "/job/");
            (
                format!("{base}/job/{job}/lastCompletedBuild/api/json?tree=number,result"),
                format!("Basic {encoded}"),
            )
        }
        Some("Bitrise") => (
            format!(
                "https://api.bitrise.io/v0.1/apps/{}/builds?workflow={}&limit=50",
                parts[0], parts[1]
            ),
            secret.clone(),
        ),
        Some("Sentry") => {
            let env = parts
                .get(2)
                .map(|e| format!("&environment={e}"))
                .unwrap_or_default();
            (
                format!(
                    "https://sentry.io/api/0/organizations/{}/issues/?project={}&query=is%3Aunresolved{env}",
                    parts[0], parts[1]
                ),
                format!("Bearer {secret}"),
            )
        }
        Some("GCP") => (
            format!(
                "https://monitoring.googleapis.com/v3/projects/{scope}/alerts?filter=state%3DOPEN&pageSize=1000"
            ),
            format!("Bearer {secret}"),
        ),
        _ => return Err(INVALID),
    };
    if secret.is_empty() || !authorization.bytes().all(|b| (32..127).contains(&b)) {
        return Err(AUTH);
    }
    let response = http::private_get(&url, &[("Authorization", &authorization)])
        .ok_or("request failed, timed out or exceeded size limit")?;
    match response.status {
        200 => (),
        401 | 403 => return Err(AUTH),
        429 => return Err("rate limited"),
        _ => return Err("status endpoint unavailable"),
    }
    let body: Value = serde_json::from_slice(&response.body).map_err(|_| INVALID)?;
    match row["source"].as_str() {
        Some("Jenkins") => jenkins(&body),
        Some("Bitrise") => bitrise(&body, parts[1], now),
        Some("Sentry") => sentry(&body, response.header("link").as_deref()),
        Some("GCP") => alerts(&body),
        _ => Err(INVALID),
    }
}

fn jenkins(body: &Value) -> Reading {
    let number = body["number"].as_u64().ok_or(INVALID)?;
    let result = body["result"].as_str().ok_or(INVALID)?;
    let problem = match result {
        "SUCCESS" => false,
        "FAILURE" | "UNSTABLE" | "ABORTED" | "NOT_BUILT" => true,
        _ => return Err(INVALID),
    };
    let summary = format!("build #{number} {result}");
    Ok(Status {
        identity: summary.clone(),
        problem,
        summary,
    })
}

/// A dedicated E2E workflow expected today. Don't mistake a pending build for recovery.
fn bitrise(body: &Value, workflow: &str, now: i64) -> Reading {
    let today = day_number(now).ok_or(INVALID)?;
    let mut running = false;
    for build in body["data"].as_array().ok_or(INVALID)? {
        if build["triggered_workflow"] != workflow {
            return Err(INVALID);
        }
        let at = build["triggered_at"]
            .as_str()
            .and_then(iso_offset_ms)
            .and_then(day_number)
            .ok_or(INVALID)?;
        if at != today {
            continue;
        }
        let problem = match build["status"].as_u64() {
            Some(0) => {
                running = true;
                continue;
            }
            Some(1) => false,
            Some(2..=4) => true,
            _ => return Err(INVALID),
        };
        let slug = build["slug"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or(INVALID)?;
        let number = build["build_number"].as_u64().ok_or(INVALID)?;
        let result = if !problem {
            "passed"
        } else if build["status"] == 3 || build["status"] == 4 {
            "aborted"
        } else {
            "failed"
        };
        return Ok(Status {
            identity: sha256(format!("{slug}:{result}").as_bytes()),
            problem,
            summary: format!("build #{number} {result}"),
        });
    }
    if running {
        return Err("workflow still running");
    }
    Ok(Status {
        identity: format!("missing-{today}"),
        problem: true,
        summary: "no workflow run today".into(),
    })
}

/// Only a complete snapshot can signal recovery. Never follow a provider-supplied URL.
const PARTIAL: &str = "too many results for one check";

fn sentry(body: &Value, link: Option<&str>) -> Reading {
    if link.is_some_and(|links| {
        links
            .split(',')
            .any(|l| l.contains("rel=\"next\"") && l.contains("results=\"true\""))
    }) {
        return Err(PARTIAL);
    }
    let mut issues = Vec::new();
    for issue in body.as_array().ok_or(INVALID)? {
        let id = issue["id"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or(INVALID)?;
        if issue["status"] != "unresolved" {
            return Err(INVALID);
        }
        issues.push(json!([id, issue["substatus"], issue["priority"], issue["level"]]).to_string());
    }
    snapshot(issues, "unresolved issues")
}

fn alerts(body: &Value) -> Reading {
    if body.get("nextPageToken").is_some_and(|s| s != "") {
        return Err(PARTIAL);
    }
    let mut alerts = Vec::new();
    if body.as_object().is_some_and(|obj| obj.is_empty()) {
        return snapshot(alerts, "open alerts");
    }
    for alert in body["alerts"].as_array().ok_or(INVALID)? {
        let name = alert["name"]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or(INVALID)?;
        match alert["state"].as_str() {
            Some("OPEN") => alerts.push(json!([name, alert["policy"]["severity"]]).to_string()),
            Some("CLOSED") => (),
            _ => return Err(INVALID),
        }
    }
    snapshot(alerts, "open alerts")
}

fn snapshot(mut ids: Vec<String>, kind: &str) -> Reading {
    ids.sort_unstable();
    Ok(Status {
        identity: sha256(json!(ids).to_string().as_bytes()),
        problem: !ids.is_empty(),
        summary: format!("{} {kind}", ids.len()),
    })
}
