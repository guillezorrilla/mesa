//! Native Claude Code and Codex conversations as sessions/native/history.ts `nativeHistory` lists
//! them (`mesa history`), through each agent's transcripts (agents/claude/transcripts.ts,
//! agents/codex/rollouts.ts and transcripts.ts), and `mesa history search`'s refusals and its
//! answer where there is nothing to search (sessions/native/search.ts). Only for a home where no
//! profile has a session record: with one, the original says which are imported or held elsewhere.
//! A line serde_json cannot read where JSON.parse might (`parsed`) goes to the original. A cwd or
//! name is held as js_json::key_of holds a JS string, so one with a lone surrogate answers too.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{say_data, usage_error};

const LIMIT: usize = 100;
const UNSUPPORTED: &str = "No qualified native CLI history source";

/// A native conversation on disk (TranscriptRow), with the Mesa session that imported it and
/// whether another profile's session holds it.
pub(crate) struct Row {
    pub agent: &'static str,
    pub id: String,
    /// Held as js_json::key_of holds it (`plain` for a Rust string).
    pub cwd: String,
    pub updated_at: String,
    /// When its thread started (a Codex rollout's `timestamp`); empty for Claude Code's.
    pub started_at: String,
    pub file: PathBuf,
    imported_as: Option<String>,
    held_elsewhere: bool,
}

/// mesa history <project>.
pub fn history(call: &Call) -> Option<ExitCode> {
    let rows = match listed(call) {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    let home = crate::profile::context::home();
    let shown: Vec<Value> = rows
        .iter()
        .take(LIMIT)
        .map(|row| {
            let cwd = crate::shared::formats::js_json::held_text(&row.cwd);
            let mut out =
                json!({"agent": row.agent, "id": row.id, "cwd": cwd, "updatedAt": row.updated_at});
            // A name line serde_json cannot read is no name.
            let name = match row.agent {
                "claude" => claude_name(&row.file),
                _ => codex_name(&codex_home(&home).join("session_index.jsonl"), &row.id),
            };
            if let Some(name) = name.flatten() {
                out["name"] = crate::shared::formats::js_json::held_text(&name);
            }
            if let Some(id) = &row.imported_as {
                out["importedAs"] = json!(id);
            }
            if row.held_elsewhere {
                out["heldElsewhere"] = json!(true);
            }
            out
        })
        .collect();
    let marks: Vec<String> = rows
        .iter()
        .take(LIMIT)
        .map(|r| match (&r.imported_as, r.held_elsewhere) {
            (Some(id), _) => format!("imported as {id}"),
            (None, true) => "other profile".into(),
            (None, false) => String::new(),
        })
        .collect();
    // stdout writes a lone surrogate as U+FFFD, one UTF-16 unit as it was.
    let cwds: Vec<String> = rows
        .iter()
        .map(|r| crate::shared::formats::js_json::held_lossy(&r.cwd))
        .collect();
    let cells: Vec<Vec<&str>> = rows
        .iter()
        .zip(&marks)
        .zip(&cwds)
        .map(|((r, mark), cwd)| vec![r.id.as_str(), r.agent, cwd.as_str(), mark.as_str()])
        .collect();
    let mut text = crate::cli::columns::columns(&cells);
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
    if let Err(code) = crate::profile::config::loaded(call) {
        return Some(code);
    }
    let query = call.rest("words").join(" ");
    let needle = crate::shared::formats::schema::js_trim(&query);
    let length = needle.encode_utf16().count();
    if !(2..=200).contains(&length) || needle.contains('\0') {
        return Some(usage_error(
            call.json,
            "conversation search needs 2-200 characters",
        ));
    }
    let rows = match listed(call) {
        Ok(rows) => rows,
        Err(code) => return Some(code),
    };
    let Some(data) =
        crate::sessions::native::conversation_search::search(&rows, rows.len(), needle)
    else {
        let message = "the conversations do not read for a search";
        return Some(crate::cli::output::fail(call.json, "internal", message));
    };
    let hits = data["hits"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    // An excerpt holding half a pair is written with U+FFFD, as Node writes it.
    let cells: Vec<Vec<String>> = hits
        .iter()
        .map(|h| {
            ["id", "agent", "role", "excerpt"]
                .iter()
                .map(|k| crate::shared::formats::js_json::lossy(&h[*k]).unwrap_or_default())
                .collect()
        })
        .collect();
    let cells: Vec<Vec<&str>> = cells
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let mut lines = vec![if hits.is_empty() {
        "no matching conversation text".to_owned()
    } else {
        crate::cli::columns::columns(&cells).join("\n")
    }];
    if data["truncated"] == true {
        lines.push("partial results: search bounds reached".into());
    }
    lines.push(format!("antigravity search unavailable: {UNSUPPORTED}"));
    Some(say_data(call.json, &data, &lines.join("\n")))
}

fn unsupported() -> Value {
    json!([{"agent": "antigravity", "reason": UNSUPPORTED}])
}

/// `profile::home` for sessions/board/look.rs, which still takes an Option.
pub(crate) fn home() -> Option<String> {
    Some(crate::profile::context::home())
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
/// findProject, then this profile's records (store.list, which refuses one that does not read),
/// other profiles' agent session ids, and the conversations whose cwd is in the project's folder.
fn listed(call: &Call) -> Result<Vec<Row>, ExitCode> {
    let json = call.json;
    let name = call.arg("project");
    let file = crate::profile::context::path_of(call, "registry");
    let unread = |what: String| crate::cli::output::fail(json, "invalid_config", &what);
    let no_registry = || unread(format!("{file} does not read as the project registry"));
    crate::projects::registry::open_project(call, name)?;
    let registry = crate::projects::registry::registry(Path::new(&file)).ok_or_else(no_registry)?;
    // INFALLIBLE: opened found the project in this registry.
    let entry = registry
        .iter()
        .find(|e| e["name"] == name)
        .expect("a registered project");
    let root = crate::shared::formats::js_json::hold(entry["path"].as_str().unwrap_or_default());
    let sessions = crate::profile::context::path_of(call, "sessions");
    let scanned = crate::sessions::record::store::scan(Path::new(&sessions))
        .filter(|(_, unreadable)| *unreadable == 0);
    let Some((records, _)) = scanned else {
        return Err(unread(format!(
            "a session record in {sessions} does not read"
        )));
    };
    let mut imported: Vec<(String, String)> = Vec::new();
    for r in &records {
        let Some(native) = r
            .get("agentSessionId")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let id = r["id"].as_str().unwrap_or_default().to_owned();
        match imported.iter_mut().find(|(n, _)| n == native) {
            Some(slot) => slot.1 = id,
            None => imported.push((native.to_owned(), id)),
        }
    }
    let lost = |what: &str| crate::cli::output::fail(json, "internal", what);
    let elsewhere = elsewhere(call).ok_or_else(|| lost("other profiles' records do not read"))?;
    let home = crate::profile::context::home();
    let mut rows =
        conversations(&home, None).ok_or_else(|| lost("the native conversations do not read"))?;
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
    Ok(rows)
}

/// otherProfilesSessions: the agent session ids the records of this home's other profiles hold.
pub(crate) fn elsewhere(call: &Call) -> Option<Vec<String>> {
    let home = crate::profile::context::home();
    let profile = crate::profile::context::current(call);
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
        let (records, _) =
            crate::sessions::record::store::scan(Path::new(paths["sessions"].as_str()?))?;
        ids.extend(
            records
                .iter()
                .filter_map(|r| r.get("agentSessionId")?.as_str())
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

/// nativeConversations: Claude Code's conversations, then Codex's, each with its transcript; with
/// `since` (epoch ms), only those last written then or later, the others not opened.
pub(crate) fn conversations(home: &str, since: Option<i64>) -> Option<Vec<Row>> {
    let mut rows = claude_history(
        &env_dir("CLAUDE_CONFIG_DIR", home, ".claude").join("projects"),
        since,
    )?;
    rows.extend(codex_history(&codex_home(home).join("sessions"), since)?);
    Some(rows)
}

/// recentThreads: the interactive Codex threads whose rollout was written at or after `since`.
pub(crate) fn conversations_codex(home: &str, since: i64) -> Option<Vec<Row>> {
    codex_history(&codex_home(home).join("sessions"), Some(since))
}

/// nativePrompt: a conversation's first prompt on one line of at most 60 characters, and when its
/// file was last written; neither when the file is gone. `None` when unsure.
pub(crate) fn first_prompt(file: &Path, agent: &str) -> Option<(Option<String>, Option<String>)> {
    let Some(updated) = mtime(file) else {
        return Some((None, None));
    };
    let unsure = std::cell::Cell::new(false);
    let found = |head: &str| -> Option<Option<String>> {
        for raw in head.split('\n') {
            let line = match crate::shared::formats::js_json::parse_lossy(raw) {
                None => continue,
                Some(Value::Null) => return None,
                Some(line) => line,
            };
            for text in user_texts(&line, agent)? {
                if let Some(prompt) = text
                    .as_str()
                    .map(crate::shared::formats::schema::js_trim)
                    .filter(|p| {
                        !p.is_empty()
                            && !["<", "Caveat:", "# AGENTS.md", "The following is the Codex"]
                                .iter()
                                .any(|s| p.starts_with(s))
                    })
                {
                    return Some(Some(prompt.to_owned()));
                }
            }
        }
        Some(None)
    };
    let Ok(head) = file_head(file, 1 << 20, |h| match found(h) {
        None => {
            unsure.set(true);
            true
        }
        Some(found) => found.is_some(),
    }) else {
        return Some((None, None));
    };
    if unsure.get() {
        return None;
    }
    let prompt = found(&head)?.map(|p| {
        clip(
            &crate::sessions::native::conversation_search::spaced(&p),
            60,
        )
    });
    Some((prompt, Some(updated)))
}

/// transcripts.ts `promptsIn`: the person's first `count` prompts in transcript `file`, read
/// from its head until they are found; none when it does not read.
pub(crate) fn prompts(file: &Path, agent: &str, count: usize) -> Vec<String> {
    let found = |head: &str| -> Vec<String> {
        let mut prompts = Vec::new();
        for raw in head.split('\n') {
            let Some(line) = crate::shared::formats::js_json::parse_lossy(raw) else {
                continue;
            };
            for text in user_texts(&line, agent).unwrap_or_default() {
                let prompt = text
                    .as_str()
                    .map(crate::shared::formats::schema::js_trim)
                    .filter(|p| {
                        !p.is_empty()
                            && !["<", "Caveat:", "# AGENTS.md", "The following is the Codex"]
                                .iter()
                                .any(|s| p.starts_with(s))
                    });
                prompts.extend(prompt.map(str::to_owned));
                if prompts.len() == count {
                    return prompts;
                }
            }
        }
        prompts
    };
    file_head(file, 1 << 20, |h| found(h).len() == count).map_or_else(|_| Vec::new(), |h| found(&h))
}

/// A transcript line's texts the person wrote (each agent's userText); `None` where JavaScript
/// would throw.
fn user_texts<'a>(line: &'a Value, agent: &str) -> Option<Vec<&'a Value>> {
    let field = |v: &'a Value, k: &str| v.as_object().and_then(|o| o.get(k));
    let (blocks, kind) = if agent == "claude" {
        let message = field(line, "message");
        if field(line, "type") != Some(&json!("user"))
            || field(line, "isMeta").is_some_and(crate::shared::formats::js_json::truthy)
            || message.and_then(|m| field(m, "role")) != Some(&json!("user"))
        {
            return Some(Vec::new());
        }
        match message.and_then(|m| field(m, "content")) {
            Some(text @ Value::String(_)) => return Some(vec![text]),
            Some(Value::Array(blocks)) => (blocks, "text"),
            _ => return Some(Vec::new()),
        }
    } else {
        let payload = field(line, "payload");
        if field(line, "type") != Some(&json!("response_item"))
            || payload.and_then(|p| field(p, "type")) != Some(&json!("message"))
            || payload.and_then(|p| field(p, "role")) != Some(&json!("user"))
        {
            return Some(Vec::new());
        }
        match payload.and_then(|p| field(p, "content")) {
            Some(Value::Array(blocks)) => (blocks, "input_text"),
            _ => return Some(Vec::new()),
        }
    };
    let mut texts = Vec::new();
    for b in blocks {
        if b.is_null() {
            return None;
        }
        if field(b, "type") == Some(&json!(kind)) {
            texts.push(field(b, "text").unwrap_or(&Value::Null));
        }
    }
    Some(texts)
}

/// clip: whole when it fits in `max` code points, else cut, trimmed and ended with `...`.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let cut: String = text.chars().take(max - 3).collect();
    format!(
        "{}...",
        cut.trim_end_matches(crate::shared::formats::schema::is_js_space)
    )
}

/// A file's mtime in epoch ms as Node's Date holds it.
pub(crate) fn mtime_ms(file: &Path) -> Option<i64> {
    let modified = fs::metadata(file).ok()?.modified().ok()?;
    let since = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    let ms = since.as_secs() as f64 * 1e3 + f64::from(since.subsec_nanos()) / 1e6;
    Some((ms + 0.5).floor() as i64)
}

/// mtime.toISOString() of a file, following links as statSync does: Node's Date is
/// Math.round(sec * 1e3 + nsec / 1e6), in doubles.
pub(crate) fn mtime(file: &Path) -> Option<String> {
    Some(crate::shared::state::iso(mtime_ms(file)?))
}

/// claudeHistory: <folder>/<uuid>.jsonl transcripts, each with the first cwd it names. None when
/// unsure.
fn claude_history(transcripts: &Path, since: Option<i64>) -> Option<Vec<Row>> {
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
            if since.is_some_and(|s| mtime_ms(&file).is_none_or(|m| m < s)) {
                continue;
            }
            let Some(updated_at) = mtime(&file) else {
                continue;
            };
            let Ok(head) = file_head(&file, 1 << 20, |h| cwd_of(h) != Some(None)) else {
                continue;
            };
            // `if (cwd)`: an empty cwd makes no row.
            if let Some(cwd) = cwd_of(&head)?.filter(|c| !c.is_empty()) {
                let id = name[..name.len() - 6].to_owned();
                rows.push(Row {
                    agent: "claude",
                    id,
                    cwd,
                    updated_at,
                    started_at: String::new(),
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
pub(crate) fn cwd_of(head: &str) -> Option<Option<String>> {
    for line in head.split('\n') {
        if let Some(entry) = line_entry(line)
            && let Some(cwd) = held_str(entry.get("cwd"))
        {
            return Some(Some(cwd));
        }
    }
    Some(None)
}

/// JSON.parse of a transcript line as an object, every value JS reads held (js_json::parse_js);
/// none when it is no object or does not parse.
fn line_entry(line: &str) -> Option<serde_json::Map<String, Value>> {
    crate::shared::formats::js_json::entries(&crate::shared::formats::js_json::parse_js(line)?)
        .cloned()
}

/// `typeof value === 'string'`: the string held as js_json::key_of holds it, none for another type.
fn held_str(value: Option<&Value>) -> Option<String> {
    value.and_then(crate::shared::formats::js_json::text_of)
}

/// A held cwd or name as a Rust string for readers that need one; None (unsure) for one with a
/// lone surrogate.
pub(crate) fn plain(held: Option<String>) -> Option<Option<String>> {
    match held {
        None => Some(None),
        Some(text) => crate::shared::formats::js_json::held_plain(&text).map(Some),
    }
}

/// JSON.parse of a line (shared/formats/js_json.rs), `Some(None)` when it is no object or does not parse.
pub(crate) fn parsed(line: &str) -> Option<Option<serde_json::Map<String, Value>>> {
    Some(match crate::shared::formats::js_json::parse_lossy(line) {
        Some(Value::Object(entry)) => Some(entry),
        _ => None,
    })
}

/// lib/file-head.ts fileHead: the start of file as UTF-8, read in steps doubling from 32 KiB until
/// enough, the file's end, or limit bytes.
pub(crate) fn file_head(
    file: &Path,
    limit: usize,
    enough: impl Fn(&str) -> bool,
) -> std::io::Result<String> {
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
pub(crate) fn last_matching_line<T>(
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

/// transcripts.ts named: a string trimmed (held as held_str holds it), none when blank.
fn named(value: Option<&Value>) -> Option<Option<String>> {
    let text = held_str(value).unwrap_or_default();
    let text = crate::shared::formats::schema::js_trim(&text);
    Some((!text.is_empty()).then(|| text.to_owned()))
}

/// claudeName: the latest custom-title in the last MiB, else its latest ai-title; none when the
/// file cannot be read (nativeName's catch). None when unsure.
pub(crate) fn claude_name(file: &Path) -> Option<Option<String>> {
    let mut ai: Option<String> = None;
    let custom = last_matching_line(file, Some(1 << 20), |line| {
        if !line.contains("-title\"") {
            return Some(None);
        }
        let Some(entry) = line_entry(line) else {
            return Some(None);
        };
        match entry.get("type").and_then(Value::as_str) {
            Some("custom-title") => Some(named(entry.get("customTitle"))?),
            Some("ai-title") => {
                if ai.is_none() {
                    ai = named(entry.get("aiTitle"))?;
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
pub(crate) fn codex_name(index: &Path, id: &str) -> Option<Option<String>> {
    if !index.exists() {
        return Some(None);
    }
    let found = last_matching_line(index, None, |line| {
        if !line.contains(id) {
            return Some(None);
        }
        let Some(entry) = line_entry(line) else {
            return Some(None);
        };
        if entry.get("id").and_then(Value::as_str) != Some(id) {
            return Some(None);
        }
        Some(Some(named(entry.get("thread_name"))?.unwrap_or_default()))
    });
    match found {
        Err(_) => Some(None),
        Ok(found) => Some(found?.filter(|name| !name.is_empty())),
    }
}

/// codexHistory: every rollout-*.jsonl under the sessions folder whose first line names an
/// interactive thread. None when unsure.
fn codex_history(sessions: &Path, since: Option<i64>) -> Option<Vec<Row>> {
    let mut rows = Vec::new();
    for file in rollout_files(sessions)? {
        if since.is_some_and(|s| mtime_ms(&file).is_none_or(|m| m < s)) {
            continue;
        }
        let Some(updated_at) = mtime(&file) else {
            continue;
        };
        let Ok(head) = file_head(&file, 256 << 10, |h| h.contains('\n')) else {
            continue;
        };
        let first = head.split('\n').next().unwrap_or_default();
        if let Some((id, cwd)) = thread_of(first)? {
            let started_at = line_entry(first)
                .and_then(|m| {
                    m.get("payload")?
                        .get("timestamp")?
                        .as_str()
                        .map(str::to_owned)
                })
                .unwrap_or_default();
            rows.push(Row {
                agent: "codex",
                id,
                cwd,
                updated_at,
                started_at,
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
pub(crate) fn thread_of(first: &str) -> Option<Option<(String, String)>> {
    let Some(meta) = line_entry(first) else {
        return Some(None);
    };
    let payload = meta
        .get("payload")
        .and_then(crate::shared::formats::js_json::entries);
    let field = |k: &str| payload.and_then(|p| p.get(k)).and_then(Value::as_str);
    let valid = meta.get("type").and_then(Value::as_str) == Some("session_meta")
        && field("id").is_some_and(uuid)
        && field("timestamp").is_some_and(crate::shared::formats::schema::iso_datetime)
        && field("originator") == Some("codex-tui");
    if !valid {
        return Some(None);
    }
    let cwd = held_str(payload.and_then(|p| p.get("cwd")));
    Some(cwd.map(|cwd| (field("id").unwrap_or_default().to_owned(), cwd)))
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

    /// The fuzz twin against core's claudeHistory, claudeName and codexHistory on generated
    /// transcripts: `HISTORY_TWIN=<cases.jsonl>`, each `[case folder, JSON of what node read]`.
    /// A reader unsure of a value (None) counts apart, never as an answer.
    #[test]
    #[ignore]
    fn twin_against_core() {
        let path = std::env::var("HISTORY_TWIN").unwrap();
        let (mut ok, mut unsure, mut bad) = (0, 0, Vec::new());
        for line in std::fs::read_to_string(path).unwrap().lines() {
            let (dir, node): (String, String) = serde_json::from_str(line).unwrap();
            let dir = Path::new(&dir);
            let file = dir.join("transcripts/p/0a1b2c3d-0000-4000-8000-00000000000f.jsonl");
            let got = (|| {
                let held = |t: &str| crate::shared::formats::js_json::held_text(t);
                let cwds: Vec<Value> = claude_history(&dir.join("transcripts"), None)?
                    .into_iter()
                    .map(|r| held(&r.cwd))
                    .collect();
                let name = claude_name(&file)?.map(|n| held(&n));
                let codex: Vec<(String, Value)> =
                    codex_history(&dir.join("home/.codex/sessions"), None)?
                        .into_iter()
                        .map(|r| (r.id, held(&r.cwd)))
                        .collect();
                Some(crate::shared::formats::js_json::compact(
                    &serde_json::json!({"cwds": cwds, "name": name, "codex": codex}),
                ))
            })();
            match got {
                None => unsure += 1,
                Some(got) if got == node => ok += 1,
                Some(got) => bad.push(format!("{dir:?}: rust {got} node {node}")),
            }
        }
        eprintln!(
            "{}",
            serde_json::json!({"ok": ok, "unsure": unsure, "bad": bad.len()})
        );
        assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(12)]);
    }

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
        assert_eq!(
            cwd_of(&format!("{{\"cwd\":\"{}ud800\"}}", '\\')),
            Some(Some(crate::shared::formats::js_json::key_of(&[0xd800])))
        );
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
