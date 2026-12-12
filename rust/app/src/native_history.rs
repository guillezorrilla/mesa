//! Native Claude Code and Codex conversations as sessions/native/history.ts `nativeHistory` lists
//! them (`mesa history`), through each agent's transcripts (agents/claude/transcripts.ts,
//! agents/codex/rollouts.ts and transcripts.ts), and `mesa history search`'s refusals and its
//! answer where there is nothing to search (sessions/native/search.ts). Only for a home where no
//! profile has a session record: with one, the original says which are imported or held elsewhere.
//! A line serde_json cannot read where JSON.parse might (`parsed`) goes to the original.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{say_data, usage_error};

const LIMIT: usize = 100;
const UNSUPPORTED: &str = "No qualified native CLI history source";

/// A native conversation on disk (TranscriptRow), with the Mesa session that imported it and
/// whether another profile's session holds it.
struct Row {
    agent: &'static str,
    id: String,
    cwd: String,
    updated_at: String,
    file: PathBuf,
    imported_as: Option<String>,
    held_elsewhere: bool,
}

/// mesa history <project>.
pub fn history(call: &Call) -> Option<ExitCode> {
    let rows = match listed(call)? {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    let home = home()?;
    let shown: Vec<Value> = rows
        .iter()
        .take(LIMIT)
        .map(|row| {
            let mut out = json!({"agent": row.agent, "id": row.id, "cwd": row.cwd, "updatedAt": row.updated_at});
            let name = match row.agent {
                "claude" => claude_name(&row.file),
                _ => codex_name(&codex_home(&home).join("session_index.jsonl"), &row.id),
            }?;
            if let Some(name) = name {
                out["name"] = json!(name);
            }
            if let Some(id) = &row.imported_as {
                out["importedAs"] = json!(id);
            }
            if row.held_elsewhere {
                out["heldElsewhere"] = json!(true);
            }
            Some(out)
        })
        .collect::<Option<_>>()?;
    let marks: Vec<String> = rows
        .iter()
        .take(LIMIT)
        .map(|r| match (&r.imported_as, r.held_elsewhere) {
            (Some(id), _) => format!("imported as {id}"),
            (None, true) => "other profile".into(),
            (None, false) => String::new(),
        })
        .collect();
    let cells: Vec<Vec<&str>> = rows
        .iter()
        .zip(&marks)
        .map(|(r, mark)| vec![r.id.as_str(), r.agent, r.cwd.as_str(), mark.as_str()])
        .collect();
    let mut text = crate::columns::columns(&cells);
    if text.is_empty() {
        text.push("no native conversations in this project".into());
    }
    if rows.len() > shown.len() {
        text.push(format!("showing newest {} of {}", shown.len(), rows.len()));
    }
    text.push(format!("antigravity history unavailable: {UNSUPPORTED}"));
    let data = json!({"rows": shown, "total": rows.len(), "unsupported": unsupported()});
    Some(say_data(call.json, &data, &text.join("\n")))
}

/// mesa history search <project> [words...]: the query's check, the project's, and no hits
/// where the project has no native conversations; any to search are the original's.
pub fn search(call: &Call) -> Option<ExitCode> {
    // nativeDeps() opens the profile first.
    if let Err(code) = crate::config::open(call)? {
        return Some(code);
    }
    let query = call.rest("words").join(" ");
    let needle = crate::schema::js_trim(&query);
    let length = needle.encode_utf16().count();
    if !(2..=200).contains(&length) || needle.contains('\0') {
        return Some(usage_error(
            call.json,
            "conversation search needs 2-200 characters",
        ));
    }
    let rows = match listed(call)? {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    if !rows.is_empty() {
        return None;
    }
    let data =
        json!({"hits": [], "filesSearched": 0, "truncated": false, "unsupported": unsupported()});
    let text =
        format!("no matching conversation text\nantigravity search unavailable: {UNSUPPORTED}");
    Some(say_data(call.json, &data, &text))
}

fn unsupported() -> Value {
    json!([{"agent": "antigravity", "reason": UNSUPPORTED}])
}

pub(crate) fn home() -> Option<String> {
    std::env::var("HOME").ok().filter(|h| !h.is_empty())
}

/// An agent's folder: var from the environment when set, else <home>/<default>.
pub(crate) fn env_dir(var: &str, home: &str, default: &str) -> PathBuf {
    match std::env::var(var) {
        Ok(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => Path::new(home).join(default),
    }
}

pub(crate) fn codex_home(home: &str) -> PathBuf {
    env_dir("CODEX_HOME", home, ".codex")
}

/// nativeHistory's rows for the project the call names, newest first: ctx.open(), then
/// findProject, then this profile's records (store.list, which refuses one that does not read:
/// the original's to say), other profiles' agent session ids, and the conversations whose cwd is
/// in the project's folder.
fn listed(call: &Call) -> Option<Result<Vec<Row>, ExitCode>> {
    let name = call.one("project")?;
    if let Err(code) = crate::projects::opened(call, name)? {
        return Some(Err(code));
    }
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let root = registry.iter().find(|e| e["name"] == name)?["path"]
        .as_str()?
        .to_owned();
    let sessions = crate::profile::path(call, "sessions")?;
    let (records, unreadable) = crate::session_records::scan(Path::new(&sessions))?;
    if unreadable > 0 {
        return None;
    }
    let mut imported: Vec<(String, String)> = Vec::new();
    for r in &records {
        let Some(native) = r["agentSessionId"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let id = r["id"].as_str()?.to_owned();
        match imported.iter_mut().find(|(n, _)| n == native) {
            Some(slot) => slot.1 = id,
            None => imported.push((native.to_owned(), id)),
        }
    }
    let elsewhere = elsewhere(call)?;
    let home = home()?;
    let mut rows =
        claude_history(&env_dir("CLAUDE_CONFIG_DIR", &home, ".claude").join("projects"))?;
    rows.extend(codex_history(&codex_home(&home).join("sessions"))?);
    let prefix = format!("{root}/");
    rows.retain(|r| r.cwd == root || r.cwd.starts_with(&prefix));
    // A stable sort, as Array.prototype.sort; ISO times of one shape compare as bytes.
    rows.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    for row in &mut rows {
        row.imported_as = imported
            .iter()
            .find(|(n, _)| *n == row.id)
            .map(|(_, id)| id.clone());
        row.held_elsewhere = elsewhere.contains(&row.id);
    }
    Some(Ok(rows))
}

/// otherProfilesSessions: the agent session ids the records of this home's other profiles hold.
fn elsewhere(call: &Call) -> Option<Vec<String>> {
    let home = home()?;
    let profile = crate::profile::name(call)?;
    let mut ids = Vec::new();
    let Ok(entries) = fs::read_dir(Path::new(&home).join(".mesa")) else {
        return Some(ids);
    };
    for entry in entries {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok()?;
        if !entry.file_type().ok()?.is_dir() || name == profile {
            continue;
        }
        let paths: Value = profile_paths::port::profile_paths(home.clone(), name).ok()?;
        let (records, _) = crate::session_records::scan(Path::new(paths["sessions"].as_str()?))?;
        ids.extend(
            records
                .iter()
                .filter_map(|r| r["agentSessionId"].as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
        );
    }
    Some(ids)
}

/// readdirSync's names, sorted as libuv's scandir sorts them (strcmp).
pub(crate) fn sorted(dir: &Path) -> Option<Vec<fs::DirEntry>> {
    let mut entries: Vec<fs::DirEntry> = fs::read_dir(dir).ok()?.collect::<Result<_, _>>().ok()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    Some(entries)
}

/// mtime.toISOString() of a file, following links as statSync does: Node's Date is
/// Math.round(sec * 1e3 + nsec / 1e6), in doubles.
fn mtime(file: &Path) -> Option<String> {
    let modified = fs::metadata(file).ok()?.modified().ok()?;
    let since = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    let ms = since.as_secs() as f64 * 1e3 + f64::from(since.subsec_nanos()) / 1e6;
    Some(crate::state::iso((ms + 0.5).floor() as i64))
}

/// claudeHistory: <folder>/<uuid>.jsonl transcripts, each with the first cwd it names. None when
/// unsure.
fn claude_history(transcripts: &Path) -> Option<Vec<Row>> {
    let mut rows = Vec::new();
    let Some(folders) = sorted(transcripts) else {
        return Some(rows);
    };
    for folder in folders {
        if !folder.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let Some(entries) = sorted(&folder.path()) else {
            continue;
        };
        for entry in entries {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if !entry.file_type().is_ok_and(|t| t.is_file()) || !transcript_name(name) {
                continue;
            }
            let file = entry.path();
            let Some(updated_at) = mtime(&file) else {
                continue;
            };
            let Ok(head) = file_head(&file, 1 << 20, |h| cwd_of(h) != Some(None)) else {
                continue;
            };
            if let Some(cwd) = cwd_of(&head)? {
                let id = name[..name.len() - 6].to_owned();
                rows.push(Row {
                    agent: "claude",
                    id,
                    cwd,
                    updated_at,
                    file,
                    imported_as: None,
                    held_elsewhere: false,
                });
            }
        }
    }
    Some(rows)
}

/// <8 hex>-<4>-<4>-<4>-<12>.jsonl in lowercase hex.
fn transcript_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".jsonl") else {
        return false;
    };
    let parts: Vec<&str> = stem.split('-').collect();
    let hex = |p: &str| {
        p.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    parts.len() == 5
        && parts
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(p, n)| p.len() == n && hex(p))
}

/// cwdOf: the first line of head naming a cwd; None when unsure.
fn cwd_of(head: &str) -> Option<Option<String>> {
    for line in head.split('\n') {
        if let Some(entry) = parsed(line)?
            && let Some(cwd) = entry.get("cwd").and_then(Value::as_str)
        {
            return Some(Some(cwd.to_owned()));
        }
    }
    Some(None)
}

/// JSON.parse of a line, `Some(None)` when it is no object or does not parse. `None` (unsure)
/// for a line serde_json refuses that JSON.parse may take: a surrogate escape, a number past
/// f64's range, nesting past serde's limit.
pub(crate) fn parsed(line: &str) -> Option<Option<serde_json::Map<String, Value>>> {
    match serde_json::from_str::<Value>(line) {
        Ok(Value::Object(entry)) => Some(Some(entry)),
        Ok(_) => Some(None),
        Err(_) if risky(line) => None,
        Err(_) => Some(None),
    }
}

fn risky(line: &str) -> bool {
    let b = line.as_bytes();
    let surrogate = b
        .windows(3)
        .any(|w| w[0] == b'\\' && w[1] == b'u' && matches!(w[2], b'd' | b'D'));
    let exponent = b
        .windows(2)
        .any(|w| w[0].is_ascii_digit() && matches!(w[1], b'e' | b'E'));
    let deep = b.iter().filter(|c| matches!(c, b'[' | b'{')).count() >= 100;
    surrogate || exponent || deep
}

/// lib/file-head.ts fileHead: the start of file as UTF-8, read in steps doubling from 32 KiB until
/// enough, the file's end, or limit bytes.
fn file_head(file: &Path, limit: usize, enough: impl Fn(&str) -> bool) -> std::io::Result<String> {
    let mut f = fs::File::open(file)?;
    let mut head: Vec<u8> = Vec::new();
    let mut step = 32 << 10;
    loop {
        let want = step.min(limit - head.len());
        let mut chunk = vec![0u8; want];
        let mut read = 0;
        while read < want {
            match f.read(&mut chunk[read..])? {
                0 => break,
                n => read += n,
            }
        }
        head.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&head).into_owned();
        if read < want || head.len() >= limit || enough(&text) {
            return Ok(text);
        }
        step *= 2;
    }
}

/// lib/file-tail.ts lastMatchingLine: read on each line from the end of file (its last limit
/// bytes, a line cut there skipped) until one gives a value; None from read is unsure.
fn last_matching_line<T>(
    file: &Path,
    limit: Option<u64>,
    mut read: impl FnMut(&str) -> Option<Option<T>>,
) -> std::io::Result<Option<Option<T>>> {
    let mut f = fs::File::open(file)?;
    let size = f.metadata()?.len();
    let floor = limit.map_or(0, |l| size.saturating_sub(l));
    f.seek(SeekFrom::Start(floor))?;
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes)?;
    bytes.truncate(usize::try_from(size - floor).unwrap_or(usize::MAX));
    let from = if floor > 0 {
        match bytes.iter().position(|b| *b == b'\n') {
            Some(cut) => cut + 1,
            None => return Ok(Some(None)),
        }
    } else {
        0
    };
    for line in bytes[from..].split(|b| *b == b'\n').rev() {
        match read(&String::from_utf8_lossy(line)) {
            None => return Ok(None),
            Some(Some(found)) => return Ok(Some(Some(found))),
            Some(None) => {}
        }
    }
    Ok(Some(None))
}

/// transcripts.ts named: a string trimmed, none when blank.
fn named(value: Option<&Value>) -> Option<String> {
    let text = crate::schema::js_trim(value?.as_str()?);
    (!text.is_empty()).then(|| text.to_owned())
}

/// claudeName: the latest custom-title in the last MiB, else its latest ai-title; none when the
/// file cannot be read (nativeName's catch). None when unsure.
fn claude_name(file: &Path) -> Option<Option<String>> {
    let mut ai: Option<String> = None;
    let custom = last_matching_line(file, Some(1 << 20), |line| {
        if !line.contains("-title\"") {
            return Some(None);
        }
        let Some(entry) = parsed(line)? else {
            return Some(None);
        };
        match entry.get("type").and_then(Value::as_str) {
            Some("custom-title") => Some(named(entry.get("customTitle"))),
            Some("ai-title") => {
                if ai.is_none() {
                    ai = named(entry.get("aiTitle"));
                }
                Some(None)
            }
            _ => Some(None),
        }
    });
    match custom {
        Err(_) => Some(None),
        Ok(None) => None,
        Ok(Some(custom)) => Some(custom.or(ai)),
    }
}

/// codexName: the thread_name of the session index's last line for id. None when unsure.
fn codex_name(index: &Path, id: &str) -> Option<Option<String>> {
    if !index.exists() {
        return Some(None);
    }
    let found = last_matching_line(index, None, |line| {
        if !line.contains(id) {
            return Some(None);
        }
        let Some(entry) = parsed(line)? else {
            return Some(None);
        };
        Some(
            (entry.get("id").and_then(Value::as_str) == Some(id))
                .then(|| named(entry.get("thread_name")).unwrap_or_default()),
        )
    });
    match found {
        Err(_) => Some(None),
        Ok(found) => Some(found?.filter(|name| !name.is_empty())),
    }
}

/// codexHistory: every rollout-*.jsonl under the sessions folder whose first line names an
/// interactive thread. None when unsure.
fn codex_history(sessions: &Path) -> Option<Vec<Row>> {
    let mut rows = Vec::new();
    for file in rollout_files(sessions)? {
        let Some(updated_at) = mtime(&file) else {
            continue;
        };
        let Ok(head) = file_head(&file, 256 << 10, |h| h.contains('\n')) else {
            continue;
        };
        let first = head.split('\n').next().unwrap_or_default();
        if let Some((id, cwd)) = thread_of(first)? {
            rows.push(Row {
                agent: "codex",
                id,
                cwd,
                updated_at,
                file,
                imported_as: None,
                held_elsewhere: false,
            });
        }
    }
    Some(rows)
}

/// readdirSync(sessions, {recursive: true}) as Node walks it (each folder sorted, folders queued
/// as found, links followed), keeping rollout-*.jsonl names; one folder that does not read makes
/// it none.
pub(crate) fn rollout_files(sessions: &Path) -> Option<Vec<PathBuf>> {
    let mut queue = vec![sessions.to_path_buf()];
    let mut files = Vec::new();
    let mut i = 0;
    while i < queue.len() {
        // shortcut: a link loop Node walks until readdir fails is cut off here, for the original.
        if queue.len() > 100_000 {
            return None;
        }
        let Some(entries) = sorted(&queue[i]) else {
            return Some(Vec::new());
        };
        for entry in entries {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_str()?;
            if fs::metadata(&path).is_ok_and(|m| m.is_dir()) {
                queue.push(path.clone());
            }
            // /^rollout-.*\.jsonl$/: its dot matches no line break.
            let plain = !name.contains(['\n', '\r', '\u{2028}', '\u{2029}']);
            if plain && name.len() >= 14 && name.starts_with("rollout-") && name.ends_with(".jsonl")
            {
                files.push(path);
            }
        }
        i += 1;
    }
    Some(files)
}

/// threadOf's MetaSchema on a rollout's first line: an interactive (codex-tui) thread's id and
/// cwd. None when unsure.
fn thread_of(first: &str) -> Option<Option<(String, String)>> {
    let Some(meta) = parsed(first)? else {
        return Some(None);
    };
    let payload = meta.get("payload").and_then(Value::as_object);
    let field = |k: &str| payload.and_then(|p| p.get(k)).and_then(Value::as_str);
    let valid = meta.get("type").and_then(Value::as_str) == Some("session_meta")
        && field("id").is_some_and(uuid)
        && field("cwd").is_some()
        && field("timestamp").is_some_and(crate::schema::iso_datetime)
        && field("originator") == Some("codex-tui");
    Some(valid.then(|| {
        let text = |k: &str| field(k).unwrap_or_default().to_owned();
        (text("id"), text("cwd"))
    }))
}

/// zod's z.uuid(): RFC 9562 versions 1-8 and variant, or the nil and max UUIDs.
fn uuid(id: &str) -> bool {
    let b = id.as_bytes();
    let hex = |r: std::ops::Range<usize>| {
        b.get(r)
            .is_some_and(|d| d.iter().all(u8::is_ascii_hexdigit))
    };
    let shaped = b.len() == 36
        && [8, 13, 18, 23].iter().all(|&i| b[i] == b'-')
        && hex(0..8)
        && hex(9..13)
        && hex(14..18)
        && hex(19..23)
        && hex(24..36);
    shaped
        && (((b'1'..=b'8').contains(&b[14]) && b"89abAB".contains(&b[19]))
            || id == "00000000-0000-0000-0000-000000000000"
            || id == "ffffffff-ffff-ffff-ffff-ffffffffffff")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_lines() {
        assert!(transcript_name(
            "0a1b2c3d-0000-4000-8000-00000000000f.jsonl"
        ));
        assert!(!transcript_name(
            "0A1B2C3D-0000-4000-8000-00000000000f.jsonl"
        ));
        assert!(uuid("0a1b2c3d-0000-4000-8000-00000000000f"));
        assert!(!uuid("0a1b2c3d-0000-9000-8000-00000000000f"));
        assert_eq!(
            cwd_of("{\"x\":1}\n{\"cwd\":\"/a\"}\n{\"cwd\":\"/b\"}"),
            Some(Some("/a".into()))
        );
        assert_eq!(cwd_of("{\"cwd\":\"/a"), Some(None));
        // A lone surrogate JSON.parse reads and serde_json refuses.
        assert_eq!(cwd_of(&format!("{{\"cwd\":\"{}ud800\"}}", '\\')), None);
        let meta = r#"{"type":"session_meta","payload":{"id":"0a1b2c3d-0000-4000-8000-00000000000f","cwd":"/a","timestamp":"2026-01-02T03:04:05.678Z","originator":"codex-tui"}}"#;
        let thread = Some(Some((
            "0a1b2c3d-0000-4000-8000-00000000000f".into(),
            "/a".into(),
        )));
        assert_eq!(thread_of(meta), thread);
        assert_eq!(
            thread_of(&meta.replace("codex-tui", "codex_exec")),
            Some(None)
        );
    }
}
