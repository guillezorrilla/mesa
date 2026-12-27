//! The app cases of `mesa usage` (tests/cases), each run by tests/common.

use crate::common;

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
fn usage_prices_saved_astra_6_3_readings() {
    let live = common::Live::new();
    let now = common::now();
    let row = |id: &str, cached: u64| {
        serde_json::json!({
            "id": id, "session": "astra001", "agent": "codex", "nativeSessionId": "thread",
            "model": "gpt-6.3-astra", "at": now, "source": "codex-rollout",
            "tokens": {"input": 10000, "output": 2000, "cacheRead": cached, "cacheWrite": 1000},
            "priceVersion": null, "estimatedCostUsd": null
        })
    };
    let rows = [row("short", 100_000), row("long", 300_000)];
    live.write(
        &format!(".mesa/default/usage/{}.json", &now[..7]),
        &serde_json::to_string(&rows).unwrap(),
    );
    let report = live.json(&["usage", "--json"], &[]);
    let data = &report["data"];
    // The two requests cost $0.21 and $0.54, including the long-context premium.
    assert_eq!(data["breakdown"][0]["totals"]["estimatedCostUsd"], 0.75);
    assert_eq!(data["periods"]["7d"]["estimatedCostUsd"], 0.75);
    assert_eq!(data["periods"]["7d"]["excluded"], 0);
}

#[test]
fn usage_prices_all_agents_from_one_catalog() {
    use serde_json::{Value, json};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let live = common::Live::new();
    let now = common::now();
    let hits = Arc::new(AtomicUsize::new(0));
    let count = hits.clone();
    let base = common::http::serve(&live, move |request| {
        assert_eq!(request.line, "GET /models.dev/api.json HTTP/1.1");
        assert!(request.body.is_empty() && request.header("authorization").is_none());
        let attempt = count.fetch_add(1, Ordering::SeqCst);
        let mut feed = json!({
            "anthropic": {"models": {
                "claude-tide-20261101": {"cost": {"input": 5, "output": 25}},
                "claude-tide-20261201": {"cost": {"input": 3, "output": 15, "cache_read": 0.3}}
            }},
            "openai": {"models": {"gpt-6.3-astra": {"cost": {"input": 7, "output": 35,
                "tiers": [{"tier": {"type": "context", "size": 272000}, "input": 14, "output": 50}]}}}},
            "google": {"models": {"gemini-tide": {"cost": {"input": 2 + attempt, "output": 10, "cache_read": 0.5}}}}
        });
        let gemini = &mut feed["google"]["models"]["gemini-tide"]["cost"];
        if attempt == 2 {
            gemini["input"] = json!(-1);
        } else if attempt == 3 {
            gemini["tiers"] =
                json!([{"tier":{"type":"context","size":200000},"input":6,"output":20}]);
        }
        Some((200, String::new(), feed.to_string().into_bytes()))
    });
    common::prs::also(&live, "curl", "-q*) ;; *) exit 1 ;;");
    live.session(
        "tide0001",
        json!({"agent": "antigravity", "agentSessionId": "tide"}),
    );
    let transcript =
        ".gemini/antigravity-cli/brain/tide/.system_generated/logs/transcript_full.jsonl";
    live.write(transcript,
        &json!({"type":"PLANNER_RESPONSE","source":"MODEL","step_index":1,"created_at":now,
            "model":"gemini-tide-high","input_tokens":100000, "cache_read_tokens":200000,"output_tokens":10000}).to_string());
    let row = |agent: &str, model: &str, source: &str| {
        json!({
            "id": agent, "session": "tide0002", "agent": agent, "model": model, "source": source,
            "nativeSessionId": "tide", "at": now, "tokens": {"input": 500000, "output": 0, "cacheRead": 0, "cacheWrite": 0}
        })
    };
    // One-hour writes cost twice the input rate even without a short-write price.
    let mut claude = row("claude", "claude-tide-20261201", "claude-transcript");
    claude["tokens"] = json!({"input": 300000, "output": 0, "cacheRead": 0,
        "cacheWrite": 100000, "cacheWrite5m": 0, "cacheWrite1h": 100000});
    let rows = [
        claude,
        row("codex", "openai/gpt-6.3-astra", "codex-rollout"),
    ];
    live.write(
        &format!(".mesa/default/usage/{}.json", &now[..7]),
        &serde_json::to_string(&rows).unwrap(),
    );
    let usage =
        || live.json(&["usage", "--json"], &[("MESA_TEST_BASE_URL", &base)])["data"].clone();
    let first = usage();
    assert_eq!(first["periods"]["7d"]["estimatedCostUsd"], 8.9);
    assert_eq!(first["periods"]["7d"]["excluded"], 0);
    let month = format!(".mesa/default/usage/{}", &now[..7]);
    assert!(!live.read(&format!("{month}.json")).contains("antigravity"));
    assert!(
        live.read(&format!("{month}.antigravity.json"))
            .contains("gemini-tide")
    );
    assert_eq!(usage(), first);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    let expire = || {
        let file = ".mesa/default/model-prices.json";
        let mut cache: Value = serde_json::from_str(&live.read(file)).unwrap();
        cache["next_check"] = json!(0);
        live.write(file, &cache.to_string());
    };
    expire();
    let changed = usage();
    assert_eq!(changed["periods"]["7d"]["estimatedCostUsd"], 9);
    expire();
    assert_eq!(usage(), changed);
    // A new context tier missing its cache price cannot displace a usable rate.
    expire();
    assert_eq!(usage(), changed);
    assert_eq!(hits.load(Ordering::SeqCst), 4);
    // The feed has no cache prices for Astra. Cached requests still have an offline price.
    let mut cached = rows[1].clone();
    cached["tokens"]["cacheRead"] = json!(100000);
    live.write(
        &format!("{month}.json"),
        &json!([rows[0], cached]).to_string(),
    );
    assert_eq!(usage()["periods"]["7d"]["estimatedCostUsd"], 10.08);
    let config = ".mesa/default/config.yaml";
    live.write(
        config,
        &live.read(config).replace(
            "prices: {}",
            "prices: {claude-tide: {input: 1, output: 2, cacheRead: 0.1}}",
        ),
    );
    assert_eq!(usage()["periods"]["7d"]["estimatedCostUsd"], 9.08);

    // Keep the good reply and flag the session on every read until the other reply is readable.
    let broken = json!({"source":"MODEL","type":"PLANNER_RESPONSE","input_tokens":100});
    live.write(
        transcript,
        &format!("{}\n{broken}\n", live.read(transcript)),
    );
    let partial = usage();
    assert_eq!(partial["periods"]["7d"]["estimatedCostUsd"], 9.08);
    assert_eq!(partial["periods"]["7d"]["excluded"], 1);
    assert_eq!(usage(), partial);

    let mut incomplete: Value =
        serde_json::from_str(live.read(transcript).lines().next().unwrap()).unwrap();
    incomplete["output_tokens"] = Value::Null;
    live.write(transcript, &incomplete.to_string());
    let reread = usage();
    assert_eq!(reread["periods"]["7d"]["estimatedCostUsd"], 9.08);
    assert_eq!(reread["periods"]["7d"]["excluded"], 1);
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
            "[ \"$1\" = --version ] && {{ echo {version}; exit 0; }}\necho \"$* $AGY_CLI_DISABLE_AUTO_UPDATE\" >> \"$HOME/agy-reads\"\n{usage}\n"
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
fn antigravity_is_read_from_agy_on_the_poll_at_most_every_5_minutes() {
    let live = common::Live::new();
    agy(&live, "1.5.30", &format!("echo '{AGY_USAGE}'"));
    // A plain read asks no provider.
    assert_eq!(limits(&live, &[])[0]["status"], "no-data");
    assert!(!live.home.join("agy-reads").exists());
    let agents = limits(&live, &["--poll"]);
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
    // As orca runs it: agy usage on 1.5.22 or newer, with its auto-update off.
    assert_eq!(live.read("agy-reads"), "usage --output-format json true\n");
    limits(&live, &["--poll"]);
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
fn a_limit_agy_names_no_window_for_still_shows() {
    let live = common::Live::new();
    let usage = AGY_USAGE.replace(r#""window":"weekly","#, "");
    agy(&live, "1.5.30", &format!("echo '{usage}'"));
    let ag = &limits(&live, &["--poll"])[0];
    assert_eq!(ag["limits"][0]["window"], "Plan");
    assert_eq!(ag["limits"][0]["percent"], 25);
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
    let kept = &limits(&live, &["--poll"])[0];
    assert_eq!(kept["limits"][0]["percent"], 40, "{kept}");
    assert_eq!(kept["stale"], true);
    live.write(".mesa/default/usage-limits.json", "{}");
    let old = &limits(&live, &["--poll"])[0];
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
    let out = &limits(&live, &["--poll"])[0];
    assert!(started.elapsed().as_secs() < 20);
    assert_eq!(out["status"], "not-signed-in");
    // It waits for a refresh, as orca holds a sign-in read: no browser opens in the background.
    live.write(
        ".mesa/default/usage-limits.json",
        r#"{"antigravity":{"at":"2026-01-01T00:00:00.000Z","status":"not-signed-in","reason":"agy is not signed in; run agy login"}}"#,
    );
    let held = live.json(&["usage", "limits", "--poll", "--json"], &[]);
    assert_eq!(
        held["data"]["refreshed"][0]["reason"],
        "agy is not signed in; refresh to try again"
    );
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
    let agents = limits(&live, &["--poll"]);
    let words: Vec<_> = agents
        .iter()
        .map(|a| (a["agent"].as_str().unwrap(), a["status"].as_str()))
        .collect();
    assert_eq!(
        words,
        [
            ("antigravity", None),
            ("claude", Some("not-signed-in")),
            ("codex", Some("unavailable"))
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
    // A reset read a little apart is the same window, and extra usage is no plan limit.
    live.write(
        ".mesa/default/usage-limits.json",
        &reading("2099-01-03T17:59:58.000Z").replace(
            r#"{"label":"5-hour limit","kind":"5h","percent":12}"#,
            r#"{"label":"Extra usage","kind":"extra-usage","percent":99}"#,
        ),
    );
    assert_eq!(limits(&live, &[])[0]["limits"][1]["percent"], 99);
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

/// An invented Claude Code token; the test fails if it shows anywhere Mesa writes.
const TOKEN: &str = "sk-ant-oat01-invented-7f3a9c";

/// Claude Code signed in, its login in a fake Keychain item, and a fake curl answering `status`
/// with `body`: it logs its argv, each request's URL line, what it is told of redirects, and
/// `auth` when the token came as a bearer.
fn claude_provider(live: &common::Live, status: &str, body: &str) {
    live.tool(
        "claude",
        r#"[ "$1" = auth ] && { echo '{"loggedIn":true,"subscriptionType":"max"}'; exit 0; }; exit 1"#,
    );
    live.tool(
        "security",
        &format!(
            "[ \"$1 $3\" = 'find-generic-password Claude Code-credentials' ] && {{ echo '{{\"claudeAiOauth\":{{\"accessToken\":\"{TOKEN}\"}}}}'; exit 0; }}; exit 44"
        ),
    );
    live.tool(
        "curl",
        &format!(
            "cfg=$(cat)\necho \"$*\" >> \"$HOME/curl-argv\"\nprintf '%s\\n' \"$cfg\" | grep location > \"$HOME/curl-redirects\"\nprintf '%s\\n' \"$cfg\" | grep '^url' >> \"$HOME/curl-urls\"\ncase \"$cfg\" in *'Bearer {TOKEN}'*) echo auth >> \"$HOME/curl-auth\" ;; esac\nprintf 'HTTP/1.1 {status}\\r\\ncontent-type: application/json\\r\\n\\r\\n%s' '{body}'\n"
        ),
    );
}

const CLAUDE_USAGE: &str = r#"{"five_hour":{"utilization":42,"resets_at":"2099-01-01T05:00:00Z"},"seven_day":{"utilization":17,"resets_at":"2099-01-05T00:00:00Z"},"seven_day_opus":{"utilization":64,"resets_at":"2099-01-05T00:00:00Z"}}"#;

/// Every file under the home and the case's folder, with the binary's outputs, holds no token.
fn assert_no_token(live: &common::Live, outputs: &[String]) {
    fn walk(dir: &std::path::Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if std::fs::read(&path)
                .is_ok_and(|b| String::from_utf8_lossy(&b).contains(TOKEN))
            {
                found.push(path.display().to_string());
            }
        }
    }
    let mut found = Vec::new();
    walk(&live.home, &mut found);
    walk(&live.cwd, &mut found);
    assert!(found.is_empty(), "the token was written to {found:?}");
    assert!(
        outputs.iter().all(|o| !o.contains(TOKEN)),
        "the token was printed"
    );
}

#[test]
fn claude_is_polled_with_its_own_login_and_the_token_goes_nowhere_else() {
    let live = common::Live::new();
    claude_provider(&live, "200 OK", CLAUDE_USAGE);
    let (code, out, err) = live.run(&["usage", "limits", "--poll", "--json"], "", &[]);
    assert_eq!(code, Some(0), "{err}");
    let answer: serde_json::Value = serde_json::from_str(&out).unwrap();
    let claude = &answer["data"]["agents"][0];
    assert_eq!(claude["source"], "poll");
    assert_eq!(claude["plan"], "max");
    assert_eq!(claude["tightest"]["window"], "Opus weekly");
    assert_eq!(claude["limits"][0]["percent"], 42);
    assert_eq!(live.read("curl-auth"), "auth\n");
    assert_eq!(
        live.read("curl-urls"),
        "url = \"https://api.anthropic.com/api/oauth/usage\"\n"
    );
    // The token is for that host alone, and is not among curl's arguments (assert_no_token reads
    // the log of them below).
    assert_eq!(live.read("curl-redirects"), "no-location\n");
    assert_eq!(live.read("curl-argv"), "-K -\n");
    // Polled 5 minutes ago or less: not again; a refresh asks now.
    let (_, again, _) = live.run(&["usage", "limits", "--poll", "--json"], "", &[]);
    assert_eq!(live.read("curl-urls").lines().count(), 1);
    let (_, text, _) = live.run(&["usage", "limits", "--refresh"], "", &[]);
    assert_eq!(live.read("curl-urls").lines().count(), 2);
    assert!(text.contains("(polled)"), "{text}");
    assert_no_token(&live, &[out, err, again, text]);
}

#[test]
fn a_sign_in_that_only_the_keychain_has_is_polled_without_a_refresh() {
    let live = common::Live::new();
    // The Keychain says when the item was written, and with -w alone what is in it.
    let written = |at: &str| {
        let own = format!(
            "case \"$*\" in *-w) echo '{{\"claudeAiOauth\":{{\"accessToken\":\"{TOKEN}\"}}}}' ;; *) echo '    \"mdat\"<timedate>=0x3230  \"{at}Z\\000\"' ;; esac"
        );
        live.tool("security", &own);
    };
    claude_provider(&live, "401 Unauthorized", "{}");
    written("20260101000000");
    assert_eq!(limits(&live, &["--poll"])[0]["status"], "not-signed-in");
    limits(&live, &["--poll"]);
    assert_eq!(live.read("curl-urls").lines().count(), 1);
    claude_provider(&live, "200 OK", CLAUDE_USAGE);
    written("20990101000000");
    assert_eq!(limits(&live, &["--poll"])[0]["source"], "poll");
}

#[test]
fn polling_off_sends_nothing_and_keeps_only_what_sessions_report() {
    let live = common::Live::new();
    claude_provider(&live, "200 OK", CLAUDE_USAGE);
    limits(&live, &["--poll"]);
    live.json(
        &["config", "set", "usage.polling.claude", "off", "--json"],
        &[],
    );
    live.write(
        ".mesa/default/usage-limits.json",
        r#"{"claude":{"at":"2026-01-01T00:00:00.000Z","source":"/usage","limits":[{"label":"Current session","kind":"5h","percent":7}]}}"#,
    );
    let claude = &limits(&live, &["--refresh"])[0];
    assert_eq!(claude["source"], "/usage");
    assert_eq!(claude["limits"][0]["percent"], 7);
    assert_eq!(live.read("curl-urls").lines().count(), 1);
    assert!(
        !live
            .read(".mesa/default/usage-polled.json")
            .contains("claude")
    );
}

#[test]
fn a_401_reads_not_signed_in_and_waits_for_a_refresh_and_a_failure_backs_off() {
    let live = common::Live::new();
    claude_provider(&live, "401 Unauthorized", r#"{"error":"invalid"}"#);
    let claude = &limits(&live, &["--poll"])[0];
    assert_eq!(claude["status"], "not-signed-in");
    assert_eq!(claude["poll"]["reason"], "Not signed in");
    // Long past 5 minutes, the poll still waits for a refresh.
    let polled = live.read(".mesa/default/usage-polled.json");
    live.write(
        ".mesa/default/usage-polled.json",
        &polled.replace("\"triedAt\": \"20", "\"triedAt\": \"19"),
    );
    limits(&live, &["--poll"]);
    assert_eq!(live.read("curl-urls").lines().count(), 1);
    limits(&live, &["--refresh"]);
    assert_eq!(live.read("curl-urls").lines().count(), 2);
    // A sign-in in any terminal ends the wait, once.
    live.write(".claude/.credentials.json", "{}");
    limits(&live, &["--poll"]);
    limits(&live, &["--poll"]);
    assert_eq!(live.read("curl-urls").lines().count(), 3);
    // A server error backs off past the 5 minutes, keeping what the session reported.
    claude_provider(&live, "500 Internal Server Error", "{}");
    live.write(
        ".mesa/default/usage-limits.json",
        r#"{"claude":{"at":"2026-01-01T00:00:00.000Z","source":"/usage","limits":[{"label":"Current session","kind":"5h","percent":7}]}}"#,
    );
    let claude = &limits(&live, &["--refresh"])[0];
    assert_eq!(claude["source"], "/usage");
    assert_eq!(claude["poll"]["reason"], "Anthropic answered 500");
    let polled = live.read(".mesa/default/usage-polled.json");
    live.write(
        ".mesa/default/usage-polled.json",
        &polled.replace("\"triedAt\": \"20", "\"triedAt\": \"19"),
    );
    let skipped = live.json(&["usage", "limits", "--poll", "--json"], &[]);
    assert_eq!(
        skipped["data"]["refreshed"][0]["reason"],
        "backing off after a failed read"
    );
    assert_eq!(live.read("curl-urls").lines().count(), 4);
}

/// Every way a poll fails leaves the token out of the output, the files and curl's arguments.
#[test]
fn a_failed_poll_keeps_the_token_to_itself() {
    for (status, body, reason) in [
        ("401 Unauthorized", "{}", "Not signed in"),
        ("500 Internal Server Error", TOKEN, "Anthropic answered 500"),
        (
            "302 Found\\r\\nlocation: https://elsewhere.example/",
            "",
            "Anthropic answered 302",
        ),
        ("200 OK", TOKEN, "Anthropic's answer named no limit"),
    ] {
        let live = common::Live::new();
        claude_provider(&live, status, body);
        let (_, out, err) = live.run(&["usage", "limits", "--poll", "--json"], "", &[]);
        assert!(out.contains(reason), "{status}: {out}");
        let (_, text, also) = live.run(&["usage", "limits", "--refresh"], "", &[]);
        assert_eq!(live.read("curl-auth"), "auth\nauth\n");
        assert_eq!(live.read("curl-argv"), "-K -\n-K -\n");
        assert_no_token(&live, &[out, err, text, also]);
    }
    // curl itself failing, its config echoed as an error would.
    let live = common::Live::new();
    claude_provider(&live, "200 OK", "{}");
    live.tool("curl", "cat >&2; exit 7");
    let (_, out, err) = live.run(&["usage", "limits", "--poll", "--json"], "", &[]);
    assert!(out.contains("Anthropic did not answer"), "{out}");
    assert_no_token(&live, &[out, err]);
}

/// A fake Codex whose app-server answers a limits read (a 5-hour limit hit, two reset credits)
/// and spends a credit per new key as `$HOME/outcome` says, logging each try's key in `tries` and
/// each spent one in `consumed`; `drop` in it spends and answers nothing, as a dropped
/// connection, `error` spends and answers an error, and `old` has no such method.
fn codex_provider(live: &common::Live) {
    live.tool(
        "codex",
        r#"[ "$1" = login ] && { echo 'Logged in using ChatGPT'; exit 0; }
while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*) echo '{"id":1,"result":{"userAgent":"codex/0.0.0-invented"}}' ;;
    *'account/rateLimits/read'*) echo '{"id":2,"result":{"rateLimits":{"limitId":"codex","planType":"plus","primary":{"usedPercent":100,"windowDurationMins":300,"resetsAt":4070908800},"secondary":{"usedPercent":30,"windowDurationMins":10080}},"rateLimitResetCredits":{"availableCount":2,"credits":[{"id":"c1","status":"available","grantedAt":1,"expiresAt":4071000000,"resetType":"codexRateLimits"}]}}}' ;;
    *'account/rateLimitResetCredit/consume'*)
      key=$(printf '%s' "$line" | sed 's/.*"idempotencyKey":"\([^"]*\)".*/\1/')
      echo "$key" >> "$HOME/tries"
      outcome=$(cat "$HOME/outcome")
      [ "$outcome" = old ] && { echo '{"id":2,"error":{"code":-32601,"message":"no such method"}}'; continue; }
      if grep -qx "$key" "$HOME/consumed" 2>/dev/null; then echo '{"id":2,"result":{"outcome":"alreadyRedeemed"}}'; continue; fi
      echo "$key" >> "$HOME/consumed"
      [ "$outcome" = drop ] && exit 0
      [ "$outcome" = error ] && { echo '{"id":2,"error":{"code":-32603,"message":"the stream broke"}}'; continue; }
      echo "{\"id\":2,\"result\":{\"outcome\":\"$outcome\"}}" ;;
  esac
done
"#,
    );
}

#[test]
fn codex_is_polled_through_its_app_server_with_its_reset_credits() {
    let live = common::Live::new();
    codex_provider(&live);
    let codex = &limits(&live, &["--poll"])[0];
    assert_eq!(codex["source"], "poll");
    assert_eq!(codex["plan"], "plus");
    assert_eq!(codex["tightest"]["percent"], 100);
    assert_eq!(
        codex["resetCredits"],
        serde_json::json!({"available": 2, "nextExpires": "2099-01-02T01:20:00.000Z"})
    );
}

#[test]
fn a_reset_spends_once_with_each_outcome_in_words() {
    let live = common::Live::new();
    codex_provider(&live);
    let refused = live.run(&["usage", "reset", "codex", "--json"], "", &[]);
    assert_eq!(refused.0, Some(2), "{refused:?}");
    assert!(
        refused
            .1
            .contains("confirm with mesa usage reset codex --yes")
    );
    let reset = |outcome: &str| {
        live.write("outcome", outcome);
        live.run(&["usage", "reset", "codex", "--yes", "--json"], "", &[])
    };
    for (said, outcome, words) in [
        (
            "reset",
            "reset",
            "Codex's limits are reset; one reset credit was spent.",
        ),
        (
            "nothingToReset",
            "nothing-eligible",
            "Nothing to reset: no Codex limit a credit can refill is hit. No credit was spent.",
        ),
        (
            "noCredit",
            "no-credit",
            "No reset credit is left on this Codex account. Nothing was spent.",
        ),
    ] {
        let (code, out, err) = reset(said);
        assert_eq!(code, Some(0), "{err}");
        let data = &serde_json::from_str::<serde_json::Value>(&out).unwrap()["data"];
        assert_eq!(data["outcome"], outcome);
        assert_eq!(data["words"], words);
        assert_eq!(data["retried"], false);
    }
    // After a reset, the limits were read again.
    assert!(
        live.read(".mesa/default/usage-polled.json")
            .contains("resetCredits")
    );
    // Polling off: no request at all.
    live.json(
        &["config", "set", "usage.polling.codex", "off", "--json"],
        &[],
    );
    let (code, out, _) = reset("reset");
    assert_eq!(code, Some(2));
    assert!(out.contains("usage.polling.codex is off"));
    assert_eq!(live.read("consumed").lines().count(), 3);
}

/// A try whose outcome is unknown (no reply, an error, an outcome Mesa does not know) may have
/// spent the credit: the next one, however late, has its key, so one credit is spent.
#[test]
fn a_reset_retried_after_an_unknown_outcome_spends_one_credit() {
    for (unknown, reason) in [
        ("drop", "Codex did not answer: it exited"),
        ("error", "the stream broke"),
        ("tideTurned", "an outcome Mesa does not know: tideTurned"),
    ] {
        let live = common::Live::new();
        codex_provider(&live);
        limits(&live, &["--poll"]);
        let reset = |outcome: &str| {
            live.write("outcome", outcome);
            live.run(&["usage", "reset", "codex", "--yes", "--json"], "", &[])
        };
        let (code, out, _) = reset(unknown);
        assert_eq!(code, Some(1));
        assert!(out.contains(reason), "{out}");
        assert!(
            out.contains("Whether a credit was spent is unknown")
                && out.contains("it retries this attempt, so no second credit is spent")
                && !out.contains("No credit was spent"),
            "{out}"
        );
        // A retry that asks nothing settles nothing: the first try may still have spent it.
        let (_, out, _) = reset("old");
        assert!(out.contains("is unknown"), "{out}");
        // Months later, it is still the same attempt.
        let file = ".mesa/default/usage-resets.json";
        let mut attempts: serde_json::Value = serde_json::from_str(&live.read(file)).unwrap();
        attempts["codex"]["at"] = "2026-01-01T00:00:00.000Z".into();
        live.write(file, &attempts.to_string());
        live.write(".mesa/default/usage-polled.json", "{}");
        let (code, out, _) = reset("reset");
        assert_eq!(code, Some(0));
        let data = &serde_json::from_str::<serde_json::Value>(&out).unwrap()["data"];
        assert_eq!(data["outcome"], "already-applied");
        assert_eq!(data["retried"], true);
        let tries = live.read("tries");
        assert_eq!(tries.lines().count(), 3);
        assert!(tries.lines().all(|key| key == data["attempt"]), "{tries}");
        assert_eq!(live.read("consumed").lines().count(), 1);
        // The limits were read again, and the attempt is settled: the next is a new one.
        assert!(
            live.read(".mesa/default/usage-polled.json")
                .contains("resetCredits")
        );
        let (_, out, _) = reset("reset");
        assert!(out.contains(r#""retried":false"#), "{out}");
        assert_eq!(live.read("consumed").lines().count(), 2);
    }
}

/// Only a try that cannot have reached the credit says none was spent, and settles.
#[test]
fn a_reset_codex_cannot_do_spends_nothing_and_says_so() {
    let live = common::Live::new();
    codex_provider(&live);
    live.write("outcome", "old");
    let reset = || live.run(&["usage", "reset", "codex", "--yes", "--json"], "", &[]);
    let (code, out, _) = reset();
    assert_eq!(code, Some(1));
    assert!(
        out.contains("No credit was spent: this Codex has no"),
        "{out}"
    );
    live.write("outcome", "reset");
    let (_, out, _) = reset();
    assert!(out.contains(r#""retried":false"#), "{out}");
    let tries = live.read("tries");
    let keys: Vec<&str> = tries.lines().collect();
    assert_ne!(keys[0], keys[1]);
    // A codex that does not get as far as the request.
    live.tool("codex", "exit 1");
    let (_, out, _) = reset();
    assert!(out.contains("No credit was spent: Codex did not"), "{out}");
}

/// A session's newer reading hits the limit: the polled reset credits and model weeks stay.
#[test]
fn a_newer_session_reading_keeps_what_only_the_poll_reports() {
    let live = common::Live::new();
    codex_provider(&live);
    limits(&live, &["--poll"]);
    live.write(
        ".mesa/default/usage-limits.json",
        r#"{"codex":{"at":"2099-01-01T00:00:00.000Z","source":"rateLimits","limits":[{"label":"5-hour limit","kind":"5h","percent":100}]}}"#,
    );
    let codex = &limits(&live, &[])[0];
    assert_eq!(codex["source"], "rateLimits");
    assert_eq!(codex["resetCredits"]["available"], 2);
    assert!(codex["resetCredits"]["at"].is_string());
    assert_eq!(codex["limits"][1]["percent"], 30);
    assert_eq!(codex["limits"][1]["at"], codex["resetCredits"]["at"]);
}

/// Antigravity's failed read is said beside the numbers it keeps.
#[test]
fn a_failed_agy_read_is_said_beside_its_last_numbers() {
    let live = common::Live::new();
    agy(&live, "1.1.10", "exit 1");
    live.write(
        ".mesa/default/usage-limits.json",
        r#"{"antigravity":{"at":"2026-01-01T00:00:00.000Z","source":"agy /usage","limits":[{"label":"Weekly Limit","kind":"weekly","percent":40}]}}"#,
    );
    let kept = &limits(&live, &["--poll"])[0];
    assert_eq!(kept["limits"][0]["percent"], 40);
    assert_eq!(kept["poll"]["status"], "unavailable");
    assert!(
        kept["poll"]["reason"]
            .as_str()
            .unwrap()
            .starts_with("agy 1.1.10 is older"),
        "{kept}"
    );
}
