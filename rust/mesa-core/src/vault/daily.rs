//! `log` and `daily` (daily/service.ts): a line appended to the vault's log.md, and the day's daily
//! note rebuilt between its mesa:daily markers from the day's meaningful receipts (receipts/store.rs)
//! and log lines, under the vault's lock, with core's errors for what does not read.

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::shared::formats::schema::is_js_space;

const START: &str = "<!-- mesa:daily:start -->";
const END: &str = "<!-- mesa:daily:end -->";
const EXPLICIT: &str = "<!-- mesa:log -->";
const INIT_MARK: &str = "vault initialised by mesa";

/// `mesa log <text>`: `logLine`.
pub fn log(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let vault = match vault_of(call) {
        Ok(vault) => vault,
        Err(code) => return Some(code),
    };
    let clean = one_line(call.arg("text"));
    if clean.is_empty() {
        return Some(usage_error(json, "a log line needs some text"));
    }
    let log = match log_failure(&vault) {
        Ok(log) => log,
        Err(failure) => return Some(failure.answer(json)),
    };
    let logged = vault_lock(&vault, || {
        let now = crate::shared::state::now_ms();
        let date = day_of(now);
        let note = prepare(&vault, &log, &date, now)?;
        let entry = format!("- {} {clean} {EXPLICIT}", crate::shared::state::iso(now));
        let shown = log.display().to_string();
        let previous = fs::read(&log).map_err(|e| failed(&e, "open", &shown))?;
        let separator = if previous.last().is_some_and(|b| *b != b'\n') {
            "\n"
        } else {
            ""
        };
        let added = format!("{separator}{entry}\n");
        fs::OpenOptions::new()
            .append(true)
            .open(&log)
            .and_then(|mut file| file.write_all(added.as_bytes()))
            .map_err(|e| failed(&e, "open", &shown))?;
        let logged = [previous.as_slice(), added.as_bytes()].concat();
        let rebuilt = rebuild(&vault, &note, &date, &logged).and_then(|built| built.write(&note));
        if let Err(failure) = rebuilt {
            let message = format!(
                "log.md persisted but {} rebuild failed; run mesa daily without logging again: {}",
                note.path, failure.message
            );
            let details = json!({"persisted": ["log.md"], "daily": note.path, "entry": entry});
            return Err(Failure::internal(message).with(details));
        }
        Ok((entry, note.path))
    });
    Some(match logged {
        Ok((entry, path)) => say_data(
            json,
            &json!({"entry": entry, "daily": path}),
            &format!("logged to log.md and {path}"),
        ),
        Err(failure) => failure.answer(json),
    })
}

/// `mesa daily [--date]`: `buildDaily`.
pub fn daily(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let vault = match vault_of(call) {
        Ok(vault) => vault,
        Err(code) => return Some(code),
    };
    let now = crate::shared::state::now_ms();
    let date = match call.values.value("date") {
        Some(date) => date.to_string(),
        None => day_of(now),
    };
    if !real_day(&date) {
        return Some(usage_error(json, "--date must be a real local YYYY-MM-DD"));
    }
    let log = match log_failure(&vault) {
        Ok(log) => log,
        Err(failure) => return Some(failure.answer(json)),
    };
    let built = vault_lock(&vault, || {
        let note = prepare(&vault, &log, &date, now)?;
        let shown = log.display().to_string();
        let logged = fs::read(&log).map_err(|e| failed(&e, "open", &shown))?;
        let built = rebuild(&vault, &note, &date, &logged)?;
        let changed = built.write(&note)?;
        Ok((note, built, changed))
    });
    let (note, built, changed) = match built {
        Ok(done) => done,
        Err(failure) => return Some(failure.answer(json)),
    };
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
}

/// An fs error core rethrows: internal, in Node's words.
fn failed(e: &std::io::Error, syscall: &str, path: &str) -> Failure {
    Failure::internal(crate::shared::state::node_error(e, syscall, path))
}

/// `localDay`: the local YYYY-MM-DD of `ms` (UTC's when the zone does not read).
fn day_of(ms: i64) -> String {
    crate::shared::local_time::at(ms).map_or_else(
        || crate::shared::state::iso(ms)[..10].to_owned(),
        |l| l.day(),
    )
}

/// The profile's vault, from its config, resolved as `vaultFile` resolves it.
fn vault_of(call: &Call) -> Result<PathBuf, ExitCode> {
    let config = crate::profile::config::loaded(call)?;
    // ConfigSchema requires the vault.
    let vault = config["vault"].as_str().unwrap_or_default();
    Ok(PathBuf::from(
        crate::sessions::record::opened::absolute(vault).unwrap_or_else(|| vault.to_owned()),
    ))
}

/// `requireLog`: the vault's log.md, in scope and there.
pub(crate) fn require_log(json: bool, vault: &Path) -> Option<Result<PathBuf, ExitCode>> {
    Some(log_failure(vault).map_err(|failure| failure.answer(json)))
}

/// `requireLog` with core's error.
pub(crate) fn log_failure(vault: &Path) -> Result<PathBuf, Failure> {
    let log = in_vault(vault, "log.md")?;
    if !log.exists() {
        let message = format!("{} not found; run mesa vault init", log.display());
        return Err(Failure::new("not_found", message));
    }
    Ok(log)
}

/// `vaultFile(vault, path)`: the file, or core's usage error for a path out of the vault's scope.
fn in_vault(vault: &Path, path: &str) -> Result<PathBuf, Failure> {
    let root = vault.to_string_lossy();
    match crate::vault::scope::out_of_scope(&root, path) {
        Some((Some(why), _)) => Err(Failure::new("usage", format!("vault path {path} is {why}"))),
        _ => Ok(vault.join(path)),
    }
}

/// `withVaultLock`: `f` holding `.mesa/lock`; a held lock is the original's to wait on.
pub(crate) fn under_lock<R>(vault: &Path, f: impl FnOnce() -> Option<R>) -> Option<R> {
    let mesa = vault.join(".mesa");
    fs::create_dir_all(&mesa).ok()?;
    crate::shared::state::locked_at(&mesa.join("lock"), f)?
}

/// `withVaultLock` as core waits on it (20 tries 250 ms apart), with its errors: the vault's
/// lockedBy, or the lock folder that cannot be made.
pub(crate) fn vault_lock<R>(
    vault: &Path,
    f: impl FnOnce() -> Result<R, Failure>,
) -> Result<R, Failure> {
    let mesa = vault.join(".mesa");
    let shown = mesa.display().to_string();
    fs::create_dir_all(&mesa).map_err(|e| failed(&e, "mkdir", &shown))?;
    let lock = mesa.join("lock");
    match crate::shared::state::waited(&lock, 20, 250, f) {
        Some(Ok(done)) => done,
        Some(Err(())) => Err(crate::shared::state::locked_by("the vault", &lock, "vault")),
        None => {
            let e = std::io::Error::from_raw_os_error(13);
            Err(failed(&e, "open", &lock.display().to_string()))
        }
    }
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

fn prepare(vault: &Path, log: &Path, date: &str, now: i64) -> Result<Note, Failure> {
    let read =
        |file: &Path| fs::read(file).map_err(|e| failed(&e, "open", &file.display().to_string()));
    preflight(log, &read(log)?)?;
    let path = format!("daily/{date}.md");
    let file = in_vault(vault, &path)?;
    let raw = if file.exists() {
        Some(read(&file)?)
    } else {
        None
    };
    if let Some(raw) = &raw {
        preflight(&file, raw)?;
    }
    let source = match &raw {
        Some(raw) => raw.clone(),
        None => {
            let at = crate::shared::local_time::at(now).map_or_else(
                || crate::shared::state::iso(now)[..16].to_owned(),
                |l| l.minute(),
            );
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
            return Err(Failure::new(
                "invalid_config",
                "daily note needs one ordered mesa:daily start/end pair",
            ));
        }
    };
    Ok(Note {
        path,
        file,
        raw,
        before,
        after,
        append,
    })
}

/// `preflight`: frontmatter that reads as a mapping, and no `locked: true`.
fn preflight(file: &Path, raw: &[u8]) -> Result<(), Failure> {
    let text = format!("{}\n", String::from_utf8_lossy(raw).replace("\r\n", "\n"));
    // `why` held as yaml::caught gives it.
    let malformed = |why: &str| {
        let file = crate::shared::formats::js_json::hold(&file.display().to_string());
        let message = format!("{file} has malformed frontmatter: {why}");
        Err(Failure::new(
            "invalid_config",
            crate::shared::formats::js_json::held_lossy(&message),
        ))
    };
    if !text.starts_with("---\n") {
        return Ok(());
    }
    let Some(closing) = text[3..].find("\n---\n") else {
        return malformed("missing closing frontmatter fence");
    };
    let yaml = &text[4..4 + closing];
    let frontmatter = if yaml.trim().is_empty() {
        Value::Null
    } else {
        match crate::shared::formats::yaml::caught(yaml) {
            Ok(value) => value,
            Err(why) => return malformed(&why),
        }
    };
    match frontmatter {
        Value::Null => Ok(()),
        Value::Object(fields) if fields.get("locked") == Some(&Value::Bool(true)) => {
            let message = format!(
                "{} is locked (locked: true in its frontmatter)",
                file.display()
            );
            Err(Failure::new("locked", message).with(json!({"reason": "note"})))
        }
        Value::Object(_) => Ok(()),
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
    fn write(&self, note: &Note) -> Result<bool, Failure> {
        let changed = note.raw.as_deref() != Some(self.next.as_slice());
        if changed {
            if let Some(folder) = note.file.parent() {
                fs::create_dir_all(folder)
                    .map_err(|e| failed(&e, "mkdir", &folder.display().to_string()))?;
            }
            crate::shared::state::written(&note.file, &self.next, 0o666)?;
        }
        Ok(changed)
    }
}

/// `rebuild` with no receipts: the day's log lines, from `log` as it will read.
fn rebuild(vault: &Path, note: &Note, date: &str, log: &[u8]) -> Result<Built, Failure> {
    let all = crate::receipts::store::list(vault).ok_or_else(|| {
        let message = format!(
            "{}: a receipt does not read",
            vault.join("receipts").display()
        );
        Failure::new("invalid_config", message)
    })?;
    let automatic: HashSet<String> = all
        .iter()
        .map(|r| one_line(&crate::receipts::store::log_line(&r.summary, &r.path)))
        .collect();
    let mut seen = HashSet::new();
    let (mut decisions, mut changes) = (Vec::new(), Vec::new());
    for r in all.iter().rev() {
        if !seen.insert(&r.id) {
            continue;
        }
        // A start V8 would roll over (a day past the month's end) is no day here.
        let Some((day, clock)) = crate::receipts::store::when(&r.started).flatten() else {
            continue;
        };
        if day != date || !crate::receipts::store::meaningful(r) {
            continue;
        }
        let target = match r.outputs.get("target") {
            Some(Value::String(target)) if in_scope(vault, target) => format!(
                " [target](<../{}>)",
                target.split('/').map(encode).collect::<Vec<_>>().join("/")
            ),
            _ => String::new(),
        };
        let line = format!(
            "- {clock} {} {}{target}",
            one_line(&r.summary),
            crate::receipts::store::link(&r.path)
        );
        if r.kind.as_deref() == Some("vault-change") {
            changes.push(line);
        } else {
            decisions.push(line);
        }
    }
    // `raw.toString('utf8')`.
    let (before, after) = (
        String::from_utf8_lossy(&note.before),
        String::from_utf8_lossy(&note.after),
    );
    let outside: HashSet<&str> = lines(&before).chain(lines(&after)).collect();
    let log = String::from_utf8_lossy(log);
    let mut logs = Vec::new();
    for line in lines(&log) {
        let Some((started, text)) = entry(line) else {
            continue;
        };
        let Some(ms) = time(started) else {
            continue;
        };
        if day_of(ms) != date {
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
    Ok(Built {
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

/// `new Date(started)` for a log line's time: the form toISOString writes, else any ISO time
/// shared/formats/schema.rs reads; anything else is no date here (shortcut: V8 reads more forms, such as
/// `Jan 2 2026`; port Date.parse if logs carry them).
fn time(started: &str) -> Option<i64> {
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
        return crate::shared::formats::schema::iso_ms(started);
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
    Some(
        ((days_from_civil(year, month, day) * 24 + hour) * 60 + minute) * 60_000
            + second * 1000
            + milli,
    )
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
    crate::shared::formats::schema::js_trim(&out).to_string()
}

/// `!outOfScope(vault, target)` for a receipt's target.
fn in_scope(vault: &Path, target: &str) -> bool {
    let root = vault.to_string_lossy();
    matches!(
        crate::vault::scope::out_of_scope(&root, target),
        Some((None, _))
    )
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
        assert_eq!(time("2026-01-02T03:04:05.006Z"), Some(1_767_323_045_006));
        assert_eq!(time("now"), None);
        assert!(real_day("2024-02-29") && !real_day("2023-02-29") && !real_day("2026-1-01"));
    }
}
