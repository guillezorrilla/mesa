//! `mesa discover` (sessions/native/discovery.ts `discoverNative`, the CLI's commands/discover.ts) on a
//! machine with nothing to find: no Claude Code transcripts or Codex rollouts folder, no `claude` to
//! list running sessions, and no session records. Anything there to read goes to the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::output::{say_data, usage_error};

/// DISCOVERY_DAYS.
const DAYS: u64 = 30;
const DAY_MS: i64 = 86_400_000;

/// `wholeNumber` in the CLI's input/flags.ts: `Ok` the number, `Err` for its usage error; `None` for
/// whitespace, which JavaScript trims by its own rules.
fn whole_number(value: &str) -> Option<Result<u64, ()>> {
    if value.chars().any(char::is_whitespace) || value.contains('\u{feff}') {
        return None;
    }
    let digits = !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit());
    Some(
        value
            .parse::<u64>()
            .ok()
            .filter(|n| digits && *n < (1 << 53))
            .ok_or(()),
    )
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let days = match call.values.value("days") {
        None => DAYS,
        Some(flag) => match whole_number(flag)? {
            Ok(days) => days,
            Err(()) => {
                let message = format!("--days must be a whole number, not {flag}");
                return Some(usage_error(json, &message));
            }
        },
    };
    if let Err(code) = crate::config::open(call)? {
        return Some(code);
    }
    if !(1..=365).contains(&days) {
        let message = format!("days must be a whole number from 1 to 365, not {days}");
        return Some(usage_error(json, &message));
    }
    let home = std::env::var("HOME").ok().filter(|h| !h.is_empty())?;
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let claude_home = env("CLAUDE_CONFIG_DIR").unwrap_or_else(|| format!("{home}/.claude"));
    let codex_home = env("CODEX_HOME").unwrap_or_else(|| format!("{home}/.codex"));
    let something = crate::which::on_path("claude")
        || Path::new(&format!("{claude_home}/projects")).exists()
        || Path::new(&format!("{codex_home}/sessions")).exists();
    let sessions = crate::profile::path(call, "sessions")?;
    if something || !crate::session_records::files(Path::new(&sessions))?.is_empty() {
        return None;
    }
    // The other profiles' records are read too (otherProfilesSessions): a folder that does not list is theirs.
    let profile = crate::profile::name(call)?;
    let profiles = Path::new(&home).join(".mesa");
    if profiles.exists() {
        for entry in std::fs::read_dir(&profiles).ok()? {
            let entry = entry.ok()?;
            if entry.file_type().ok()?.is_dir() && entry.file_name() != profile.as_str() {
                crate::session_records::files(&entry.path().join("sessions"))?;
            }
        }
    }
    crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let since = crate::state::iso(crate::state::now_ms() - days as i64 * DAY_MS);
    let data = json!({
        "since": since,
        "days": days,
        "projects": [],
        "live": [],
        "conversations": [],
        "total": 0,
        "unplaced": 0,
        "truncated": false,
        "unsupported": [{"agent": "antigravity", "reason": "No qualified native CLI history source"}],
    });
    let unit = if days == 1 { "day" } else { "days" };
    Some(say_data(
        json,
        &data,
        &format!("nothing found in the last {days} {unit}"),
    ))
}

#[cfg(test)]
mod tests {
    use super::whole_number;

    #[test]
    fn days_read_as_whole_numbers() {
        assert_eq!(whole_number("7"), Some(Ok(7)));
        assert_eq!(whole_number("007"), Some(Ok(7)));
        assert_eq!(whole_number("-1"), Some(Err(())));
        assert_eq!(whole_number("1.5"), Some(Err(())));
        assert_eq!(whole_number(""), Some(Err(())));
        assert_eq!(whole_number("99999999999999999999"), Some(Err(())));
        assert_eq!(whole_number(" 7"), None);
    }
}
