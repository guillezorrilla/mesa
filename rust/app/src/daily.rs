//! `log` and `daily` (daily/service.ts): a line appended to the vault's log.md, and the day's daily
//! note rebuilt between its mesa:daily markers from the day's meaningful receipts (receipts.rs)
//! and log lines, under the vault's lock. A receipt or log line whose reading receipts.rs leaves to
//! the original, frontmatter yaml.rs leaves to it, a link on the way to a file, or the lock held
//! all go to the original, settled before a write.

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, fail_held, fail_with, say_data, usage_error};
use crate::schema::is_js_space;

const START: &str = "<!-- mesa:daily:start -->";
const END: &str = "<!-- mesa:daily:end -->";
const EXPLICIT: &str = "<!-- mesa:log -->";
const INIT_MARK: &str = "vault initialised by mesa";

/// `mesa log <text>`: `logLine`.
pub fn log(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let vault = match vault(call)? {
        Ok(vault) => vault,
        Err(code) => return Some(code),
    };
    let clean = one_line(call.one("text")?);
    if clean.is_empty() {
        return Some(usage_error(json, "a log line needs some text"));
    }
    let log = match require_log(json, &vault)? {
        Ok(log) => log,
        Err(code) => return Some(code),
    };
    under_lock(&vault, || {
        let now = crate::state::now_ms();
        let date = crate::local_time::at(now)?.day();
        let note = match prepare(json, &vault, &log, &date, now)? {
            Ok(note) => note,
            Err(code) => return Some(code),
        };
        let entry = format!("- {} {clean} {EXPLICIT}", crate::state::iso(now));
        let previous = fs::read(&log).ok()?;
        let separator = if previous.last().is_some_and(|b| *b != b'\n') {
            "\n"
        } else {
            ""
        };
        let added = format!("{separator}{entry}\n");
        let logged = [previous.as_slice(), added.as_bytes()].concat();
        let built = rebuild(&vault, &note, &date, &logged)?;
        fs::OpenOptions::new()
            .append(true)
            .open(&log)
            .and_then(|mut file| file.write_all(added.as_bytes()))
            .ok()?;
        built.write(&note)?;
        Some(say_data(
            json,
            &json!({"entry": entry, "daily": note.path}),
            &format!("logged to log.md and {}", note.path),
        ))
    })
}

/// `mesa daily [--date]`: `buildDaily`.
pub fn daily(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let vault = match vault(call)? {
        Ok(vault) => vault,
        Err(code) => return Some(code),
    };
    let now = crate::state::now_ms();
    let date = match call.values.value("date") {
        Some(date) => date.to_string(),
        None => crate::local_time::at(now)?.day(),
    };
    if !real_day(&date) {
        return Some(usage_error(json, "--date must be a real local YYYY-MM-DD"));
    }
    let log = match require_log(json, &vault)? {
        Ok(log) => log,
        Err(code) => return Some(code),
    };
    under_lock(&vault, || {
        let note = match prepare(json, &vault, &log, &date, now)? {
            Ok(note) => note,
            Err(code) => return Some(code),
        };
        let built = rebuild(&vault, &note, &date, &fs::read(&log).ok()?)?;
        let changed = built.write(&note)?;
        let data = json!({
            "path": note.path, "date": date, "changed": changed,
            "decisions": built.decisions, "changes": built.changes, "log": built.logs,
        });
        let text = format!(
            "{} {}: {} decisions, {} vault changes, {} log entries",
            if changed { "rebuilt" } else { "unchanged" },
            note.path,
            built.decisions,
            built.changes,
            built.logs
        );
        Some(say_data(json, &data, &text))
    })
}

/// The profile's vault, from its config.
pub(crate) fn vault(call: &Call) -> Option<Result<PathBuf, ExitCode>> {
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(Err(code)),
    };
    let vault = config["vault"].as_str()?;
    // vaultFile resolves the vault's path: one that is not already plain is the original's.
    let plain = vault.starts_with('/')
        && !vault.ends_with('/')
        && vault
            .split('/')
            .skip(1)
            .all(|p| !p.is_empty() && p != "." && p != "..");
    plain.then(|| Ok(PathBuf::from(vault)))
}

/// `requireLog`: the vault's log.md, a plain file.
pub(crate) fn require_log(json: bool, vault: &Path) -> Option<Result<PathBuf, ExitCode>> {
    Some(log_failure(vault)?.map_err(|f| f.answer(json)))
}

/// `require_log`'s refusal, for the caller to say.
pub(crate) fn log_failure(vault: &Path) -> Option<Result<PathBuf, crate::output::Failure>> {
    let log = vault.join("log.md");
    match fs::symlink_metadata(&log) {
        Err(_) if !log.exists() => Some(Err(crate::output::Failure::new(
            "not_found",
            format!("{} not found; run mesa vault init", log.display()),
        ))),
        Ok(meta) if meta.is_file() => Some(Ok(log)),
        _ => None,
    }
}

/// `withVaultLock`: `f` holding `.mesa/lock`; a held lock is the original's to wait on.
pub(crate) fn under_lock<R>(vault: &Path, f: impl FnOnce() -> Option<R>) -> Option<R> {
    let mesa = vault.join(".mesa");
    fs::create_dir_all(&mesa).ok()?;
    crate::state::locked_at(&mesa.join("lock"), f)?
}

/// The daily note as `prepare` reads it: its path, file, bytes, and the parts around its section.
struct Note {
    path: String,
    file: PathBuf,
    raw: Option<Vec<u8>>,
    before: Vec<u8>,
    after: Vec<u8>,
    append: bool,
}

fn prepare(
    json: bool,
    vault: &Path,
    log: &Path,
    date: &str,
    now: i64,
) -> Option<Result<Note, ExitCode>> {
    if let Err(code) = preflight(json, log, &fs::read(log).ok()?)? {
        return Some(Err(code));
    }
    let path = format!("daily/{date}.md");
    let folder = vault.join("daily");
    let file = folder.join(format!("{date}.md"));
    if fs::symlink_metadata(&folder).is_ok_and(|meta| !meta.is_dir()) {
        return None;
    }
    let raw = match fs::symlink_metadata(&file) {
        Err(_) if !file.exists() => None,
        Ok(meta) if meta.is_file() => Some(fs::read(&file).ok()?),
        _ => return None,
    };
    if let Some(raw) = &raw
        && let Err(code) = preflight(json, &file, raw)?
    {
        return Some(Err(code));
    }
    let source = match &raw {
        Some(raw) => raw.clone(),
        None => {
            let at = crate::local_time::at(now)?.minute();
            format!(
                "---\ncreated: {at}\nupdated: {at}\nsource: mesa\ntype: daily\ndate: {date}\n---\n# {date}\n\n"
            )
            .into_bytes()
        }
    };
    let (start, end) = (find(&source, START, 0), find(&source, END, 0));
    let (before, after, append) = match (start, end) {
        (None, None) => (source, Vec::new(), true),
        (Some(start), Some(end))
            if end >= start
                && find(&source, START, start + START.len()).is_none()
                && find(&source, END, end + END.len()).is_none() =>
        {
            (
                source[..start].to_vec(),
                source[end + END.len()..].to_vec(),
                false,
            )
        }
        _ => {
            return Some(Err(fail(
                json,
                "invalid_config",
                "daily note needs one ordered mesa:daily start/end pair",
            )));
        }
    };
    Some(Ok(Note {
        path,
        file,
        raw,
        before,
        after,
        append,
    }))
}

/// `preflight`: frontmatter that reads as a mapping, and no `locked: true`.
fn preflight(json: bool, file: &Path, raw: &[u8]) -> Option<Result<(), ExitCode>> {
    let text = format!("{}\n", String::from_utf8_lossy(raw).replace("\r\n", "\n"));
    // `why` held as yaml::caught gives it.
    let malformed = |why: &str| {
        let file = crate::js_json::hold(&file.display().to_string());
        let message = format!("{file} has malformed frontmatter: {why}");
        Some(Err(fail_held(json, "invalid_config", &message, None)))
    };
    if !text.starts_with("---\n") {
        return Some(Ok(()));
    }
    let Some(closing) = text[3..].find("\n---\n") else {
        return malformed("missing closing frontmatter fence");
    };
    let yaml = &text[4..4 + closing];
    let frontmatter = if yaml.trim().is_empty() {
        Value::Null
    } else {
        match crate::yaml::caught(yaml, true)? {
            Ok(value) => value,
            Err(why) => return malformed(&why),
        }
    };
    match frontmatter {
        Value::Null => Some(Ok(())),
        Value::Object(fields) if fields.get("locked") == Some(&Value::Bool(true)) => {
            let message = format!(
                "{} is locked (locked: true in its frontmatter)",
                file.display()
            );
            let details = json!({"reason": "note"});
            Some(Err(fail_with(json, "locked", &message, Some(details))))
        }
        Value::Object(_) => Some(Ok(())),
        _ => malformed("frontmatter must be a mapping"),
    }
}

/// A rebuilt note: its bytes and how many log lines it holds.
struct Built {
    next: Vec<u8>,
    decisions: usize,
    changes: usize,
    logs: usize,
}

impl Built {
    /// Writes the note when it changed; whether it did.
    fn write(&self, note: &Note) -> Option<bool> {
        let changed = note.raw.as_deref() != Some(self.next.as_slice());
        if changed {
            fs::create_dir_all(note.file.parent()?).ok()?;
            crate::state::write_atomic(&note.file, &self.next, 0o666)?;
        }
        Some(changed)
    }
}

/// `rebuild` with no receipts: the day's log lines, from `log` as it will read.
fn rebuild(vault: &Path, note: &Note, date: &str, log: &[u8]) -> Option<Built> {
    let all = crate::receipts::list(vault)?;
    let automatic: HashSet<String> = all
        .iter()
        .map(|r| one_line(&crate::receipts::log_line(&r.summary, &r.path)))
        .collect();
    let mut seen = HashSet::new();
    let (mut decisions, mut changes) = (Vec::new(), Vec::new());
    for r in all.iter().rev() {
        if !seen.insert(&r.id) {
            continue;
        }
        let Some((day, clock)) = crate::receipts::when(&r.started)? else {
            continue;
        };
        if day != date || !crate::receipts::meaningful(r) {
            continue;
        }
        let target = match r.outputs.get("target") {
            Some(Value::String(target)) if in_scope(vault, target)? => format!(
                " [target](<../{}>)",
                target.split('/').map(encode).collect::<Vec<_>>().join("/")
            ),
            _ => String::new(),
        };
        let line = format!(
            "- {clock} {} {}{target}",
            one_line(&r.summary),
            crate::receipts::link(&r.path)
        );
        if r.kind.as_deref() == Some("vault-change") {
            changes.push(line);
        } else {
            decisions.push(line);
        }
    }
    let (before, after) = (
        std::str::from_utf8(&note.before).ok()?,
        std::str::from_utf8(&note.after).ok()?,
    );
    let outside: HashSet<&str> = lines(before).chain(lines(after)).collect();
    let log = String::from_utf8_lossy(log);
    let mut logs = Vec::new();
    for line in lines(&log) {
        let Some((started, text)) = entry(line) else {
            continue;
        };
        let Some(ms) = time(started)? else {
            continue;
        };
        if crate::local_time::at(ms)?.day() != date {
            continue;
        }
        let explicit = text.ends_with(&format!(" {EXPLICIT}"));
        if !explicit && (text == INIT_MARK || automatic.contains(text) || outside.contains(line)) {
            continue;
        }
        logs.push(if explicit {
            &line[..line.len() - EXPLICIT.len() - 1]
        } else {
            line
        });
    }
    let block = format!(
        "{START}\n## Decisions\n\n{}\n\n## Vault changes\n\n{}\n\n## Log\n\n{}\n{END}",
        decisions.join("\n"),
        changes.join("\n"),
        logs.join("\n")
    );
    let separator = if note.append && note.before.last().is_some_and(|b| *b != b'\n') {
        "\n\n"
    } else {
        ""
    };
    let tail = if note.append { "\n" } else { "" };
    let next = [
        note.before.as_slice(),
        format!("{separator}{block}{tail}").as_bytes(),
        note.after.as_slice(),
    ]
    .concat();
    Some(Built {
        next,
        decisions: decisions.len(),
        changes: changes.len(),
        logs: logs.len(),
    })
}

/// `text.split(/\r?\n/)`.
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}

/// `/^- (\S+) (.*)$/`: a log line's time and text.
fn entry(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("- ")?;
    let cut = rest.find(is_js_space).unwrap_or(rest.len());
    let (started, after) = rest.split_at(cut);
    let text = after.strip_prefix(' ')?;
    // `.` stops at a line terminator, so a line holding one does not match.
    let terminator = |c: char| matches!(c, '\r' | '\u{2028}' | '\u{2029}');
    (!started.is_empty() && !text.contains(terminator)).then_some((started, text))
}

/// `new Date(started)`: `Some(None)` for a string with no digit, which is no date; `None` for one
/// not in the form toISOString writes, whose reading the original knows.
fn time(started: &str) -> Option<Option<i64>> {
    if !started.bytes().any(|b| b.is_ascii_digit()) {
        return Some(None);
    }
    let b = started.as_bytes();
    let form = b.len() == 24
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'.',
            23 => *c == b'Z',
            _ => c.is_ascii_digit(),
        });
    if !form {
        return None;
    }
    let n = |from: usize, to: usize| started[from..to].parse::<i64>().ok();
    let (year, month, day) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (hour, minute, second, milli) = (n(11, 13)?, n(14, 16)?, n(17, 19)?, n(20, 23)?);
    if !(1..=12).contains(&month)
        || day < 1
        || day > days_in(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    Some(Some(
        ((days_from_civil(year, month, day) * 24 + hour) * 60 + minute) * 60_000
            + second * 1000
            + milli,
    ))
}

/// `validLocalDay`: YYYY-MM-DD naming a real calendar day.
fn real_day(value: &str) -> bool {
    let b = value.as_bytes();
    let form = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        });
    let n = |from: usize, to: usize| {
        value
            .get(from..to)
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0)
    };
    let (year, month, day) = (n(0, 4), n(5, 7), n(8, 10));
    form && (1..=12).contains(&month) && day >= 1 && day <= days_in(year, month)
}

pub(crate) fn days_in(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Howard Hinnant's days_from_civil: days since 1970-01-01.
pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `oneLine`: every run of whitespace holding a line break becomes one space, then a trim.
pub(crate) fn one_line(text: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        if run.contains(['\r', '\n']) {
            out.push(' ');
        } else {
            out.push_str(run);
        }
        run.clear();
    };
    for c in text.chars() {
        if is_js_space(c) {
            run.push(c);
        } else {
            flush(&mut run, &mut out);
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    crate::schema::js_trim(&out).to_string()
}

/// `!outOfScope(vault, target)` for a receipt's target; `None` where a link or an odd part (an
/// empty or `.` one) leaves it to the original.
fn in_scope(vault: &Path, target: &str) -> Option<bool> {
    let parts: Vec<&str> = target.split('/').collect();
    if target.starts_with('/') || parts.contains(&"..") {
        return Some(false);
    }
    if crate::vault_scope::is_internal(target) {
        return Some(false);
    }
    if parts.iter().any(|p| p.is_empty() || *p == ".") {
        return None;
    }
    let mut at = vault.to_path_buf();
    for part in parts {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Err(_) => break,
            Ok(meta) if meta.file_type().is_symlink() => return None,
            Ok(_) => {}
        }
    }
    Some(true)
}

/// `encodeURIComponent`, with `(` and `)` escaped too.
fn encode(part: &str) -> String {
    part.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.!~*'".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn find(haystack: &[u8], needle: &str, from: usize) -> Option<usize> {
    let needle = needle.as_bytes();
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|i| i + from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_folds_breaks_only() {
        assert_eq!(one_line("  a \n\t b\r\nc  d "), "a b c  d");
    }

    #[test]
    fn reads_log_lines_as_core_does() {
        assert_eq!(
            entry("- 2026-01-02T03:04:05.006Z hi there"),
            Some(("2026-01-02T03:04:05.006Z", "hi there"))
        );
        assert_eq!(entry("- x\ty"), None);
        assert_eq!(
            time("2026-01-02T03:04:05.006Z"),
            Some(Some(1_767_323_045_006))
        );
        assert_eq!(time("now"), Some(None));
        assert_eq!(time("2026"), None);
        assert!(real_day("2024-02-29") && !real_day("2023-02-29") && !real_day("2026-1-01"));
    }
}
