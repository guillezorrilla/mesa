//! Antigravity's Plan limits (#1314 part 3, #1454): read by running agy headlessly as orca does
//! (docs/spikes/usage-polling.md): `agy usage --output-format json` on agy 1.5.22 or newer, which
//! signs in silently only, else `agy -p /usage --output-format json --print-timeout 20s` (1.1.11
//! or newer), with agy's auto-update off. Read on the app's poll (`--poll`, at most every 5
//! minutes) and on `--refresh`, never per session; a read that asks to sign in waits for a
//! refresh. agy 1.5.30 answers (numbers invented):
//!
//! ```json
//! {"status":"SUCCESS","response":"Gemini Models\tWeekly Limit Remaining\t80%\t2026-12-22T06:00:00Z\n",
//!  "command":{"name":"usage","data":{"groups":[{"name":"Gemini Models","buckets":[{"id":"gemini-weekly",
//!  "name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.8,"reset_time":"2026-12-22T06:00:00Z"}]}]}}}
//! ```
//!
//! Signed out, it prints `Authentication required. Please visit the URL to log in:` and waits a
//! minute for a code, stdin closed or not: the read stops it there.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::RecvTimeoutError;

use serde_json::{Value, json};

use crate::shared::programs::line_process::LineProcess;
use crate::usage::limits::reading::{NoReading, kind_for, kind_in, limit};

/// The oldest agy whose `/usage` this reads.
const MIN_VERSION: [u64; 3] = [1, 1, 11];
/// The first agy with `agy usage`, which never opens a browser sign-in.
const USAGE_VERSION: [u64; 3] = [1, 5, 22];
/// How long one read may run.
pub const READ_S: u64 = 30;
/// What agy prints when it is not signed in: since 1.6.3 the second.
const SIGN_IN: [&str; 2] = ["Authentication required", "Please sign in"];

fn asks_to_sign_in(text: &str) -> bool {
    SIGN_IN.iter().any(|words| text.contains(words))
}

/// Whether agy is signed in; none when it does not say.
pub fn signed_in() -> Option<bool> {
    let version = crate::shared::process::run("agy", &["--version"], 10)?;
    let said = run_usage(Path::new("/"), usage_args(&version.stdout)).ok()?;
    if asks_to_sign_in(&said) {
        return Some(false);
    }
    parse(&said).is_ok().then_some(true)
}

/// A bucket's window kind: Mesa's word for one it knows, else agy's own.
fn kind(window: &str) -> String {
    let w = window.to_lowercase();
    match kind_in(&w) {
        Some(kind) => kind.to_owned(),
        None if w.contains("5-hour") || w.contains("5 hour") => "5h".to_owned(),
        None => w,
    }
}

/// One bucket of a group as a limit; none for one switched off or with no figure.
fn bucket_limit(bucket: &Value, group: Option<&str>) -> Option<Value> {
    let left = bucket["remaining_fraction"]
        .as_f64()
        .filter(|_| bucket["disabled"] != true)?;
    let own = kind(bucket["window"].as_str().unwrap_or_default());
    // Each group shares one limit among its models: a weekly one is that group's.
    let kind = kind_for(&own, group);
    let name = bucket["name"].as_str().unwrap_or("Limit");
    let name = name.strip_suffix(" Remaining").unwrap_or(name);
    let label = group.map_or_else(|| name.to_owned(), |m| format!("{name} ({m})"));
    let percent = ((1.0 - left) * 1000.0).round() / 10.0;
    let resets = bucket["reset_time"]
        .as_str()
        .and_then(crate::shared::formats::schema::iso_ms);
    Some(limit(
        &label,
        kind,
        group.filter(|_| kind == "weekly-model"),
        percent.clamp(0.0, 100.0),
        resets,
    ))
}

/// The reading in agy's `/usage` JSON answer, or why there is none.
pub fn parse(output: &str) -> Result<Value, NoReading> {
    if asks_to_sign_in(output) {
        return Err((
            "not-signed-in",
            "agy is not signed in; run agy login".into(),
        ));
    }
    let answer = output
        .lines()
        .rev()
        .find_map(|l| {
            serde_json::from_str::<Value>(l.trim())
                .ok()
                .filter(Value::is_object)
        })
        .ok_or_else(|| {
            (
                "unavailable",
                "agy -p /usage gave no JSON answer".to_owned(),
            )
        })?;
    if answer["status"] != "SUCCESS" {
        let why = answer["error"].as_str().unwrap_or("agy -p /usage failed");
        return Err(("unavailable", why.to_owned()));
    }
    let mut limits = Vec::new();
    for group in answer["command"]["data"]["groups"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let name = group["name"].as_str().filter(|n| !n.is_empty());
        let buckets = group["buckets"].as_array().into_iter().flatten();
        limits.extend(buckets.filter_map(|bucket| bucket_limit(bucket, name)));
    }
    if limits.is_empty() {
        return Err(("no-data", "agy's /usage named no limit".into()));
    }
    Ok(json!({"limits": limits}))
}

/// `1.5.30` from `agy --version` as its three numbers.
fn parts(version: &str) -> Vec<u64> {
    version
        .trim()
        .split('.')
        .map_while(|p| p.trim().parse().ok())
        .collect()
}

/// The words agy is run with: `agy usage` when it has it (orca's choice).
fn usage_args(version: &str) -> &'static str {
    if parts(version)[..] >= USAGE_VERSION[..] {
        "agy usage --output-format json"
    } else {
        "agy -p /usage --output-format json --print-timeout 20s"
    }
}

/// `1.5.30` from `agy --version`, compared with MIN_VERSION: why it is too old, if it is.
fn too_old(version: &str) -> Option<String> {
    let parts = parts(version);
    (parts.len() == 3 && parts[..] < MIN_VERSION[..]).then(|| {
        format!(
            "agy {} is older than 1.1.11, the first with a headless /usage; update agy",
            version.trim()
        )
    })
}

/// agy's output until it ends, asks to sign in, or runs past READ_S (killed then); stdout and
/// stderr as one, in `cwd`.
fn run_usage(cwd: &Path, words: &str) -> Result<String, NoReading> {
    crate::profile::managed::rules::on("usage.limits.antigravity")
        .and_then(|()| crate::profile::managed::agents::starts("antigravity"))
        .map_err(|refused| ("unavailable", refused.message))?;
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", &format!("exec {words} 2>&1")])
        // No agy update during a read (orca's ANTIGRAVITY_PROBE_ENV).
        .env("AGY_CLI_DISABLE_AUTO_UPDATE", "true")
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let mut agy = LineProcess::start(&mut command, READ_S)
        .map_err(|e| ("unavailable", format!("agy did not start: {e}")))?;
    let mut text = String::new();
    loop {
        match agy.next_line() {
            Ok(line) => {
                text.push_str(&line);
                text.push('\n');
                if asks_to_sign_in(&line) {
                    return Ok(text);
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                agy.wait();
                return Ok(text);
            }
            Err(RecvTimeoutError::Timeout) => {
                return Err(("unavailable", format!("agy did not answer in {READ_S} s")));
            }
        }
    }
}

/// One read now: agy's version checked, then its `/usage` read, in `cwd`.
pub fn read(cwd: &Path) -> Result<Value, NoReading> {
    let version = crate::shared::process::run("agy", &["--version"], 10)
        .filter(|r| r.ok)
        .ok_or_else(|| ("unavailable", "agy --version did not answer".to_owned()))?;
    if let Some(why) = too_old(&version.stdout) {
        return Err(("unavailable", why));
    }
    parse(&run_usage(cwd, usage_args(&version.stdout))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_usage_answer_reads_as_weekly_model_limits() {
        let answer = r#"{"conversation_id":"","status":"SUCCESS","response":"Tide Models\tWeekly Limit Remaining\t75%\t2026-12-22T06:00:00Z\n","command":{"name":"usage","data":{"groups":[{"name":"Tide Models","buckets":[{"id":"tide-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.75,"reset_time":"2026-12-22T06:00:00Z"}]}]}}}"#;
        assert_eq!(
            parse(answer).unwrap()["limits"],
            json!([{"label": "Weekly Limit (Tide Models)", "kind": "weekly-model", "model": "Tide Models", "percent": 25, "resets": "2026-12-22T06:00:00.000Z"}])
        );
    }

    #[test]
    fn a_window_mesa_has_no_word_for_keeps_agy_s() {
        let answer = r#"{"status":"SUCCESS","command":{"data":{"groups":[{"buckets":[{"name":"Monthly Limit Remaining","window":"monthly","remaining_fraction":0.5}]}]}}}"#;
        assert_eq!(
            parse(answer).unwrap()["limits"],
            json!([{"label": "Monthly Limit", "kind": "monthly", "percent": 50}])
        );
    }

    #[test]
    fn signed_out_old_and_empty_each_have_a_status() {
        let signed_out = "Authentication required. Please visit the URL to log in:\n  https://accounts.example/o/oauth2/auth";
        assert_eq!(parse(signed_out).unwrap_err().0, "not-signed-in");
        let failed = r#"{"status":"ERROR","error":"authentication failed or timed out"}"#;
        assert_eq!(
            parse(failed).unwrap_err(),
            (
                "unavailable",
                "authentication failed or timed out".to_owned()
            )
        );
        assert_eq!(
            parse(r#"{"status":"SUCCESS","command":{"data":{"groups":[]}}}"#)
                .unwrap_err()
                .0,
            "no-data"
        );
        assert_eq!(parse("not json").unwrap_err().0, "unavailable");
        assert!(
            too_old("1.1.10\n")
                .unwrap()
                .starts_with("agy 1.1.10 is older than 1.1.11")
        );
        assert!(
            too_old("1.1.11").is_none()
                && too_old("1.5.30").is_none()
                && too_old("2.0.0").is_none()
        );
    }
}
