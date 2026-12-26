//! Claude Code's `/usage` reply read as data (#1218, #1314), the one reader of that text: the
//! chat's `/usage` card, its controls' usage popover and the Plan limits (usage/limits/plan_limits.rs)
//! all read it here. In Structured mode claude 2.1.347 answers (numbers invented):
//!
//! ```text
//! You are currently using your subscription to power your Claude Code usage
//!
//! Current session: 14% used · 2h 10m of 5h · resets Nov 16 at 2:10pm (America/Vancouver)
//! Current week (all models): 3% used · day 2 of 7 · resets Nov 22 at 6pm (America/Vancouver)
//! Current week (Lantern): 1% used · resets Nov 22 at 6pm (America/Vancouver)
//!
//! What's contributing to your usage?
//! Approximate · sessions on this machine only · shares overlap
//!
//! Last 24h · 594 requests · 24 sessions
//!   93%  Start fresh when you switch tasks · run /clear
//!   Top skills: /lantern 2%
//! ```
//!
//! Labels, windows and lines come from the reply; nothing here names one.

use serde_json::{Value, json};

use crate::usage::limits::reading::{kind_for, kind_in, limit};

const USED: &str = "% used";
/// What separates a limit line's parts.
const PART: &str = " \u{b7} ";

/// `^\d+(?:\.\d+)?$`.
fn is_number(s: &str) -> bool {
    let (whole, part) = s.split_once('.').unwrap_or((s, "0"));
    let digits = |d: &str| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit());
    digits(whole) && digits(part)
}

fn number(s: &str) -> Value {
    crate::shared::formats::js_json::number(s.parse().unwrap_or_default())
}

/// A `Label: 14% used · … · resets …` line as a limit: its label, percent and, as Claude wrote
/// it, when it resets; none for another line.
fn read_limit(line: &str) -> Option<Value> {
    let used = line.find(USED)?;
    let colon = line[..used].rfind(": ").filter(|c| *c > 0)?;
    let percent = &line[colon + 2..used];
    let rest = &line[used + USED.len()..];
    if !is_number(percent) || (!rest.is_empty() && !rest.starts_with(PART)) {
        return None;
    }
    let mut limit = json!({"label": &line[..colon], "percent": number(percent)});
    if let Some(resets) = rest
        .split(PART)
        .find_map(|p| p.strip_prefix("resets "))
        .filter(|r| !r.is_empty())
    {
        limit["resets"] = json!(resets);
    }
    Some(limit)
}

/// A `93%  what it says` line under a window: its share and its text.
fn share(line: &str) -> Option<Value> {
    let (percent, text) = line.split_once('%')?;
    let text = text.strip_prefix(char::is_whitespace)?.trim_start();
    (is_number(percent) && !text.is_empty())
        .then(|| json!({"percent": number(percent), "text": text}))
}

/// The report in a `/usage` reply: `{notes, limits, contributors: {heading?, notes, windows}}`,
/// or none when it names no limit.
pub fn parse(output: &str) -> Option<Value> {
    let (mut notes, mut limits) = (Vec::new(), Vec::new());
    let (mut heading, mut more) = (None, Vec::new());
    let mut windows: Vec<(String, Vec<Value>)> = Vec::new();
    for raw in output.split('\n') {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if windows.is_empty()
            && let Some(limit) = read_limit(line)
        {
            limits.push(limit);
            continue;
        }
        if limits.is_empty() {
            notes.push(line);
            continue;
        }
        // An indented line belongs to the window above it; another starts one or is a heading.
        let indented = raw.starts_with(char::is_whitespace);
        match windows.last_mut() {
            Some((_, lines)) if indented => {
                lines.push(share(line).unwrap_or_else(|| json!({"text": line})))
            }
            _ if line.starts_with("Last ") || line.contains(" requests") => {
                windows.push((line.to_owned(), Vec::new()))
            }
            None if heading.is_none() => heading = Some(line),
            None => more.push(line),
            Some((_, lines)) => lines.push(json!({"text": line})),
        }
    }
    if limits.is_empty() {
        return None;
    }
    let windows: Vec<Value> = windows
        .into_iter()
        .map(|(title, lines)| json!({"title": title, "lines": lines}))
        .collect();
    let mut contributors = json!({"notes": more, "windows": windows});
    if let Some(heading) = heading {
        contributors["heading"] = json!(heading);
    }
    Some(json!({"notes": notes, "limits": limits, "contributors": contributors}))
}

/// The report a slash command's reply carries: `/usage`'s alone.
pub fn command_report(command: &str, output: &str) -> Option<Value> {
    (command.trim() == "/usage").then(|| parse(output))?
}

/// The model a Claude limit's label names in parentheses (`Current week (Lantern)`), none for
/// `all models`.
fn label_model(label: &str) -> Option<&str> {
    let (_, model) = label.rsplit_once(" (")?;
    model.strip_suffix(')').filter(|m| *m != "all models")
}

/// The Plan limits reading of a `/usage` reply at `now_ms`; none for a reply with no limit.
pub fn reading(text: &str, now_ms: i64) -> Option<Value> {
    let report = parse(text)?;
    let limits: Vec<Value> = report["limits"]
        .as_array()?
        .iter()
        .map(|l| {
            let label = l["label"].as_str().unwrap_or_default();
            let model = label_model(label);
            let kind = match label.eq_ignore_ascii_case("extra usage") {
                true => "extra-usage",
                false => kind_for(kind_in(label).unwrap_or("5h"), model),
            };
            let percent = l["percent"].as_f64().unwrap_or_default();
            let resets = l["resets"]
                .as_str()
                .and_then(|r| crate::usage::limits::reset_time::resets_at(r, now_ms));
            limit(label, kind, model, percent, resets)
        })
        .collect();
    Some(json!({"limits": limits}))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPLY: &str = "You are currently using your subscription to power your Claude Code usage

Current session: 14% used \u{b7} 2h 10m of 5h \u{b7} resets Nov 16 at 2:10pm (America/Vancouver)
Current week (all models): 3% used \u{b7} resets Nov 22 at 6pm (America/Vancouver)

What's contributing to your usage?
Approximate \u{b7} sessions on this machine only

Last 24h \u{b7} 594 requests \u{b7} 24 sessions
  93%  Start fresh when you switch tasks
  Top skills: /lantern 2%
";

    #[test]
    fn reads_the_limits_and_what_contributes() {
        let report = parse(REPLY).unwrap();
        assert_eq!(
            report["notes"],
            json!(["You are currently using your subscription to power your Claude Code usage"])
        );
        assert_eq!(
            report["limits"],
            json!([
                {"label": "Current session", "percent": 14, "resets": "Nov 16 at 2:10pm (America/Vancouver)"},
                {"label": "Current week (all models)", "percent": 3, "resets": "Nov 22 at 6pm (America/Vancouver)"}
            ])
        );
        let c = &report["contributors"];
        assert_eq!(c["heading"], "What's contributing to your usage?");
        assert_eq!(
            c["notes"],
            json!(["Approximate \u{b7} sessions on this machine only"])
        );
        assert_eq!(
            c["windows"][0]["lines"],
            json!([{"percent": 93, "text": "Start fresh when you switch tasks"}, {"text": "Top skills: /lantern 2%"}])
        );
    }

    #[test]
    fn a_reply_with_no_limit_is_none() {
        assert_eq!(
            parse("Current session: 4% used").unwrap()["limits"],
            json!([{"label": "Current session", "percent": 4}])
        );
        assert!(parse("Usage is not available for API key accounts.").is_none());
        assert!(parse("Label: 4% used and more").is_none());
        assert!(parse("").is_none());
        assert!(command_report("/context", REPLY).is_none());
        assert!(command_report(" /usage ", REPLY).is_some());
    }

    #[test]
    fn a_claude_reply_reads_as_limits_with_kinds() {
        let now = crate::shared::formats::schema::iso_ms("2026-11-16T16:00:00.000Z").unwrap();
        let text = "Current session: 14% used \u{b7} resets 2:10pm (Etc/GMT+8)\nCurrent week (all models): 3% used\nCurrent week (Lantern): 1% used\nExtra usage: 9% used";
        let r = reading(text, now).unwrap();
        assert_eq!(
            r["limits"],
            json!([
                {"label": "Current session", "kind": "5h", "percent": 14, "resets": "2026-11-16T22:10:00.000Z"},
                {"label": "Current week (all models)", "kind": "weekly", "percent": 3},
                {"label": "Current week (Lantern)", "kind": "weekly-model", "model": "Lantern", "percent": 1},
                {"label": "Extra usage", "kind": "extra-usage", "percent": 9}
            ])
        );
        assert!(reading("no limits here", now).is_none());
    }
}
