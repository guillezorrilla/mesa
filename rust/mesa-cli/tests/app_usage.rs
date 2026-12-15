//! The app cases of `mesa usage` (tests/cases), each run by tests/common.
#![cfg(debug_assertions)]

mod common;

use common::case;

#[test]
fn usage_help() {
    case("usage-help", &["usage", "--help"], 0);
}

#[test]
fn usage_json() {
    case("usage-json", &["usage", "--json"], 0);
}

#[test]
fn usage_session_json() {
    case(
        "usage-session-json",
        &["usage", "--session", "ab12cd34", "--json"],
        0,
    );
}

#[test]
fn usage_limits_json() {
    case("usage-limits-json", &["usage", "limits", "--json"], 0);
}

#[test]
fn usage_text() {
    case("usage-text", &["usage"], 0);
}

/// A fake agy that answers `--version` with `version` and `-p /usage` with `usage`, counting its
/// reads in ~/agy-reads.
fn agy(live: &common::Live, version: &str, usage: &str) {
    live.tool(
        "agy",
        &format!(
            "[ \"$1\" = --version ] && {{ echo {version}; exit 0; }}\necho read >> \"$HOME/agy-reads\"\n{usage}\n"
        ),
    );
}

const AGY_USAGE: &str = r#"{"status":"SUCCESS","response":"","command":{"name":"usage","data":{"groups":[{"name":"Tide Models","buckets":[{"id":"tide-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.75,"reset_time":"2099-01-05T06:00:00Z"}]}]}}}"#;

fn limits(live: &common::Live, args: &[&str]) -> Vec<serde_json::Value> {
    let mut all = vec!["usage", "limits", "--json"];
    all.extend_from_slice(args);
    live.json(&all, &[])["data"]["agents"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn antigravity_is_read_from_agy_at_most_every_15_minutes() {
    let live = common::Live::new();
    agy(&live, "1.5.30", &format!("echo '{AGY_USAGE}'"));
    let agents = limits(&live, &[]);
    assert_eq!(agents.len(), 1, "{agents:?}");
    let ag = &agents[0];
    assert_eq!(ag["agent"], "antigravity");
    assert_eq!(ag["name"], "Antigravity");
    assert_eq!(ag["source"], "agy /usage");
    assert_eq!(ag["limits"][0]["kind"], "weekly-model");
    assert_eq!(ag["limits"][0]["model"], "Tide Models");
    assert_eq!(ag["limits"][0]["percent"], 25);
    assert_eq!(ag["limits"][0]["resets"], "2099-01-05T06:00:00.000Z");
    assert!(ag["limits"][0]["resetsIn"].as_i64().unwrap() > 0);
    assert_eq!(ag["tightest"]["percent"], 25);
    limits(&live, &[]);
    assert_eq!(live.read("agy-reads").lines().count(), 1);
    let refreshed = live.json(&["usage", "limits", "--refresh", "--json"], &[]);
    assert_eq!(
        refreshed["data"]["refreshed"][0],
        serde_json::json!({"agent": "antigravity", "read": true})
    );
    assert_eq!(live.read("agy-reads").lines().count(), 2);
    // Off, no background read; --refresh still reads.
    live.json(
        &["config", "set", "usage.limits.antigravity", "off", "--json"],
        &[],
    );
    live.write(".mesa/default/usage-limits.json", "{}");
    assert_eq!(
        limits(&live, &[])[0],
        serde_json::json!({"agent": "antigravity", "name": "Antigravity", "status": "unavailable", "reason": "usage.limits.antigravity is off; mesa usage limits --refresh reads it once"})
    );
    assert_eq!(live.read("agy-reads").lines().count(), 2);
    limits(&live, &["--refresh"]);
    assert_eq!(live.read("agy-reads").lines().count(), 3);
    // On again, but its status bar chip hidden: no background read either.
    live.json(
        &["config", "set", "usage.limits.antigravity", "on", "--json"],
        &[],
    );
    live.json(
        &[
            "config",
            "set",
            "appearance.statusBarHidden",
            r#"["antigravity"]"#,
            "--json",
        ],
        &[],
    );
    live.write(".mesa/default/usage-limits.json", "{}");
    assert_eq!(
        limits(&live, &[])[0]["reason"],
        "its status bar chip is hidden; mesa usage limits --refresh reads it once"
    );
    assert_eq!(live.read("agy-reads").lines().count(), 3);
}

#[test]
fn an_old_or_signed_out_agy_says_why_it_has_no_numbers() {
    let live = common::Live::new();
    agy(&live, "1.1.10", "exit 1");
    // A failed read keeps the last numbers it had.
    live.write(
        ".mesa/default/usage-limits.json",
        r#"{"antigravity":{"at":"2026-01-01T00:00:00.000Z","source":"agy /usage","limits":[{"label":"Weekly Limit (Tide Models)","kind":"weekly-model","percent":40}]}}"#,
    );
    let kept = &limits(&live, &[])[0];
    assert_eq!(kept["limits"][0]["percent"], 40, "{kept}");
    assert_eq!(kept["stale"], true);
    live.write(".mesa/default/usage-limits.json", "{}");
    let old = &limits(&live, &[])[0];
    assert_eq!(old["status"], "unavailable");
    assert!(
        old["reason"]
            .as_str()
            .unwrap()
            .starts_with("agy 1.1.10 is older than 1.1.11"),
        "{old}"
    );
    assert!(old.get("limits").is_none() && old.get("percent").is_none());

    let live = common::Live::new();
    // Signed out, agy waits a minute for a sign-in code; the read stops at its prompt.
    agy(
        &live,
        "1.5.30",
        "echo 'Authentication required. Please visit the URL to log in:'\nsleep 60",
    );
    let started = std::time::Instant::now();
    let out = &limits(&live, &[])[0];
    assert!(started.elapsed().as_secs() < 20);
    assert_eq!(out["status"], "not-signed-in");
}

#[test]
fn installed_agents_come_tightest_first_each_with_a_status_without_numbers() {
    let live = common::Live::new();
    live.tool(
        "claude",
        r#"[ "$1" = auth ] && { echo '{"loggedIn":false}'; exit 0; }; exit 1"#,
    );
    live.tool(
        "codex",
        "[ \"$1\" = login ] && { echo 'Logged in using ChatGPT'; exit 0; }; exit 1",
    );
    agy(&live, "1.5.30", &format!("echo '{AGY_USAGE}'"));
    let agents = limits(&live, &[]);
    let words: Vec<_> = agents
        .iter()
        .map(|a| (a["agent"].as_str().unwrap(), a["status"].as_str()))
        .collect();
    assert_eq!(
        words,
        [
            ("antigravity", None),
            ("claude", Some("not-signed-in")),
            ("codex", Some("no-data"))
        ]
    );
    // A tighter Codex reading moves it first.
    let usage = live.read(".mesa/default/usage-limits.json");
    let mut usage: serde_json::Value = serde_json::from_str(&usage).unwrap();
    usage["codex"] = serde_json::json!({"at": "2099-01-01T00:00:00.000Z", "source": "rateLimits", "plan": "plus", "limits": [{"label": "5-hour limit", "kind": "5h", "percent": 90}]});
    live.write(".mesa/default/usage-limits.json", &usage.to_string());
    let agents = limits(&live, &[]);
    assert_eq!(agents[0]["agent"], "codex");
    assert_eq!(agents[0]["plan"], "plus");
    assert_eq!(agents[1]["agent"], "antigravity");
    // Another call reading Antigravity: loading, until it lands.
    live.write(".mesa/default/usage-limits.json", "{}");
    live.write(".mesa/default/usage-limits.antigravity.lock", "");
    let agents = limits(&live, &[]);
    let ag = agents.iter().find(|a| a["agent"] == "antigravity").unwrap();
    assert_eq!(ag["status"], "loading");
}

#[test]
fn a_limit_at_the_warning_percent_raises_one_inbox_notice_per_window() {
    let live = common::Live::new();
    live.tool(
        "codex",
        "[ \"$1\" = login ] && { echo 'Logged in using ChatGPT'; exit 0; }; exit 1",
    );
    let reading = |resets: &str| {
        format!(
            r#"{{"codex":{{"at":"2099-01-01T00:00:00.000Z","source":"rateLimits","limits":[{{"label":"Weekly limit","kind":"weekly","percent":82,"resets":"{resets}"}},{{"label":"5-hour limit","kind":"5h","percent":12}}]}}}}"#
        )
    };
    let notices = || -> Vec<serde_json::Value> {
        live.json(&["notifications", "--json"], &[])["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["kind"] == "limit")
            .cloned()
            .collect()
    };
    live.write(
        ".mesa/default/usage-limits.json",
        &reading("2099-01-03T18:00:00.000Z"),
    );
    let agents = limits(&live, &[]);
    assert_eq!(agents[0]["limits"][0]["window"], "Weekly");
    limits(&live, &[]);
    let once = notices();
    assert_eq!(once.len(), 1, "{once:?}");
    assert_eq!(
        once[0]["title"],
        "Codex weekly limit at 82%, resets Sat 6pm"
    );
    assert_eq!(once[0]["percent"], 82);
    assert_eq!(once[0]["read"], false);
    assert_eq!(once[0]["target"], serde_json::json!({"kind": "usage"}));
    // Cleared, it stays cleared for that window.
    let id = once[0]["id"].as_str().unwrap();
    live.json(&["notifications", "clear", "--json", "--", id], &[]);
    limits(&live, &[]);
    assert!(notices().is_empty());
    // The next window warns again.
    live.write(
        ".mesa/default/usage-limits.json",
        &reading("2099-01-10T18:00:00.000Z"),
    );
    limits(&live, &[]);
    assert_eq!(notices().len(), 1);
    // 0 is off.
    live.json(&["config", "set", "usage.limitWarnAt", "0", "--json"], &[]);
    live.write(
        ".mesa/default/usage-limits.json",
        &reading("2099-01-17T18:00:00.000Z"),
    );
    limits(&live, &[]);
    assert_eq!(notices().len(), 1);
}
