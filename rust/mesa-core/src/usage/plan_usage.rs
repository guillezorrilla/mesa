//! Claude Code's `/usage` reply read as data (#1218, #1314), the one reader of that text: the
//! chat's `/usage` card, its controls' usage popover and the Plan limits (usage/plan_limits.rs)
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

const USED: &str = "% used";
/// What separates a limit line's parts.
const PART: &str = " \u{b7} ";
const DAY_MS: i64 = 86_400_000;

/// `^\d+(?:\.\d+)?$`.
fn is_number(s: &str) -> bool {
    let (whole, part) = s.split_once('.').unwrap_or((s, "0"));
    let digits = |d: &str| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit());
    digits(whole) && digits(part)
}

fn number(s: &str) -> Value {
    crate::shared::js_json::number(s.parse().unwrap_or_default())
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

/// `3:40am`, `6pm`, `15:00`: hours and minutes.
fn clock(text: &str) -> Option<(i64, i64)> {
    let lower = text.trim().to_ascii_lowercase();
    let (time, half) = match (lower.strip_suffix("am"), lower.strip_suffix("pm")) {
        (Some(t), _) => (t, Some(0)),
        (_, Some(t)) => (t, Some(12)),
        _ => (lower.as_str(), None),
    };
    let (h, m) = time.trim().split_once(':').unwrap_or((time.trim(), "0"));
    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
    let h = match half {
        Some(add) if (1..=12).contains(&h) => h % 12 + add,
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some((h, m))
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// When a reset Claude wrote happens (`Nov 16 at 2:10pm (America/Vancouver)`, `6pm
/// (America/Vancouver)`, the zone the Mac's when none is named): the first such time from
/// `now_ms` on, in milliseconds since 1970; none for text in another shape.
pub fn resets_at(text: &str, now_ms: i64) -> Option<i64> {
    use crate::shared::local_time::{offset_ms, utc_of_wall, zone_offset_ms};
    let text = text.trim();
    let (when, zone) = match text.strip_suffix(')').and_then(|t| t.rsplit_once(" (")) {
        Some((when, zone)) => (when.trim(), Some(zone)),
        None => (text, None),
    };
    let offset = |utc: i64| match zone {
        Some(zone) => zone_offset_ms(zone, utc),
        None => offset_ms(utc),
    };
    let (day, time) = match when.split_once(" at ") {
        Some((day, time)) => (Some(day), time),
        None => (None, when),
    };
    let (h, m) = clock(time)?;
    let wall_now = now_ms + offset(now_ms)?;
    let (year, month, today, _) = crate::shared::state::civil(wall_now);
    let wall = |y: i64, mo: i64, d: i64| {
        crate::vault::daily::days_from_civil(y, mo, d) * DAY_MS + (h * 60 + m) * 60_000
    };
    let wall = match day {
        Some(day) => {
            let (name, d) = day.trim().split_once(' ')?;
            let mo = MONTHS.iter().position(|m| *m == name)? as i64 + 1;
            let d: i64 = d.trim().parse().ok().filter(|d| (1..=31).contains(d))?;
            // A date a day or more behind now is next year's (a reset late in December read in January's terms).
            let this = wall(year, mo, d);
            if this < wall_now - DAY_MS {
                wall(year + 1, mo, d)
            } else {
                this
            }
        }
        None => {
            let this = wall(year, month, today);
            if this < wall_now - 60_000 {
                this + DAY_MS
            } else {
                this
            }
        }
    };
    utc_of_wall(wall, offset)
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
    fn a_reset_is_the_next_such_time_in_its_zone() {
        let at = |iso: &str| crate::shared::schema::iso_ms(iso).unwrap();
        // 2026-11-16 08:00 at UTC-8 (a fixed zone: a region's rules can change, as Vancouver's did).
        let now = at("2026-11-16T16:00:00.000Z");
        assert_eq!(
            resets_at("Nov 16 at 2:10pm (Etc/GMT+8)", now),
            Some(at("2026-11-16T22:10:00.000Z"))
        );
        assert_eq!(
            resets_at("6am (Etc/GMT+8)", now),
            Some(at("2026-11-17T14:00:00.000Z"))
        );
        assert_eq!(
            resets_at("12pm (UTC)", now),
            Some(at("2026-11-17T12:00:00.000Z"))
        );
        // January's reset read in late December is next year's.
        let december = at("2026-12-30T12:00:00.000Z");
        assert_eq!(
            resets_at("Jan 2 at 9am (UTC)", december),
            Some(at("2027-01-02T09:00:00.000Z"))
        );
        assert!(resets_at("soon", now).is_none());
        assert!(resets_at("Nov 16 at 2:10pm (../etc/passwd)", now).is_none());
    }
}
