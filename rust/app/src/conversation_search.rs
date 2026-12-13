//! `mesa history search` over conversations (sessions/native/search.ts `searchConversations`): the
//! messages in the last 2 MiB of each of a project's 100 newest native conversations, read as each
//! agent's transcripts read them (agents/claude/transcripts.ts, agents/codex/transcripts.ts
//! `messages`), newest message first, at most 30 hits. A line JSON.parse and serde_json might
//! read apart, and an excerpt that would cut a surrogate pair, are the original's.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::native_history::{Row, codex_home, env_dir, home, parsed, rollout_files, sorted};

const FILES: usize = 100;
const HITS: usize = 30;
/// MESSAGE_TAIL.
const TAIL: u64 = 2 << 20;

/// One message: its role, text and time.
pub(crate) struct Message {
    pub role: String,
    pub text: String,
    pub at: Option<String>,
}

/// The search's data, or `None` for the original.
pub fn search(rows: &[Row], total: usize, needle: &str) -> Option<Value> {
    let lower: Vec<u16> = needle.to_lowercase().encode_utf16().collect();
    let width = needle.encode_utf16().count();
    let mut hits = Vec::new();
    let mut searched = 0;
    let mut truncated = total > FILES;
    let home = home()?;
    for row in rows.iter().take(FILES) {
        let Some(file) = transcript(&home, row.agent, &row.id)? else {
            continue;
        };
        let Ok(read) = tail_lines(&file) else {
            continue;
        };
        let (lines, cut) = read;
        let messages = match row.agent {
            "claude" => claude_messages(&lines)?,
            _ => codex_messages(&lines)?,
        };
        truncated |= cut;
        searched += 1;
        for message in messages.iter().rev() {
            let text: Vec<u16> = message.text.encode_utf16().collect();
            let low: Vec<u16> = message.text.to_lowercase().encode_utf16().collect();
            let Some(index) = find(&low, &lower) else {
                continue;
            };
            let start = index.saturating_sub(70);
            let end = text.len().min(index + width + 110);
            if start > end {
                return None;
            }
            let cut = &text[start..end];
            let split = |u: u16| (0xDC00..=0xDFFF).contains(&u);
            if cut.first().is_some_and(|u| split(*u))
                || cut.last().is_some_and(|u| (0xD800..=0xDBFF).contains(u))
            {
                return None;
            }
            let body = String::from_utf16(cut).ok()?;
            let excerpt = format!(
                "{}{}{}",
                if start > 0 { "\u{2026}" } else { "" },
                spaced(&body),
                if end < text.len() { "\u{2026}" } else { "" }
            );
            let mut hit =
                json!({"agent": row.agent, "id": row.id, "cwd": row.cwd, "role": message.role});
            if let Some(at) = &message.at {
                hit["at"] = json!(at);
            }
            hit["excerpt"] = json!(excerpt);
            hits.push(hit);
            if hits.len() == HITS {
                return Some(data(hits, searched, true));
            }
        }
    }
    Some(data(hits, searched, truncated))
}

fn data(hits: Vec<Value>, searched: usize, truncated: bool) -> Value {
    json!({
        "hits": hits,
        "filesSearched": searched,
        "truncated": truncated,
        "unsupported": [{"agent": "antigravity", "reason": "No qualified native CLI history source"}],
    })
}

/// `text.replace(/\s+/g, ' ')`.
pub(crate) fn spaced(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if crate::schema::is_js_space(c) {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    out
}

fn find(hay: &[u16], needle: &[u16]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// The conversation's transcript as its agent's `file` finds it: Claude Code's in the first folder
/// holding it, Codex's the first rollout named for it. `Some(None)` when none is.
pub(crate) fn transcript(home: &str, agent: &str, id: &str) -> Option<Option<PathBuf>> {
    if agent == "claude" {
        let transcripts = env_dir("CLAUDE_CONFIG_DIR", home, ".claude").join("projects");
        if !transcripts.exists() {
            return Some(None);
        }
        let name = format!("{id}.jsonl");
        return Some(
            sorted(&transcripts)?
                .into_iter()
                .map(|e| e.path().join(&name))
                .find(|f| f.exists()),
        );
    }
    let suffix = format!("-{id}.jsonl");
    let files = rollout_files(&codex_home(home).join("sessions"))?;
    Some(files.into_iter().find(|f| {
        f.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(&suffix))
    }))
}

/// liveTail's first read: the lines in the last MESSAGE_TAIL bytes, the one cut there left out,
/// a last line with no newline kept; and whether the file is longer.
pub(crate) fn tail_lines(file: &Path) -> std::io::Result<(Vec<String>, bool)> {
    let mut f = fs::File::open(file)?;
    let size = f.metadata()?.len();
    let floor = size.saturating_sub(TAIL);
    f.seek(SeekFrom::Start(floor))?;
    let mut bytes = Vec::new();
    f.by_ref().take(size - floor).read_to_end(&mut bytes)?;
    let mut parts: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
    // The part after the last newline: a line still being written, or nothing.
    let last = parts.pop().unwrap_or_default();
    let whole = parts.len();
    let mut lines: Vec<String> = parts
        .into_iter()
        .enumerate()
        .filter(|(i, _)| floor == 0 || *i > 0)
        .map(|(_, l)| String::from_utf8_lossy(l).into_owned())
        .collect();
    if !last.is_empty() && (floor == 0 || whole > 0) {
        lines.push(String::from_utf8_lossy(last).into_owned());
    }
    Ok((lines, floor > 0))
}

/// messageOf: a user or assistant message's text, its string content or its blocks' texts and
/// tool results' joined; `Some(None)` when it is none or has no text.
fn message_of(raw: Option<&Value>, at: Option<&Value>) -> Option<Message> {
    let message = raw?.as_object()?;
    let role = message.get("role")?.as_str()?;
    if role != "user" && role != "assistant" {
        return None;
    }
    let parts: Vec<&str> = match message.get("content") {
        Some(Value::String(s)) => vec![s.as_str()],
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter_map(|part| {
                let part = part.as_object()?;
                match part.get("text") {
                    Some(Value::String(t)) => Some(t.as_str()),
                    _ if part.get("type") == Some(&json!("tool_result")) => {
                        part.get("content")?.as_str()
                    }
                    _ => None,
                }
            })
            .collect(),
        _ => Vec::new(),
    };
    let text = parts.join("\n");
    if text.is_empty() {
        return None;
    }
    let at = at.and_then(Value::as_str).map(str::to_owned);
    Some(Message {
        role: role.to_owned(),
        text,
        at,
    })
}

/// Claude Code's messageIn per line, sidechains and meta lines left out; `None` when unsure.
pub(crate) fn claude_messages(lines: &[String]) -> Option<Vec<Message>> {
    let mut messages = Vec::new();
    for line in lines {
        let Some(entry) = parsed(line)? else {
            continue;
        };
        let text = |k: &str| entry.get(k).and_then(Value::as_str);
        if text("type") == Some("system") && text("subtype") == Some("local_command") {
            let mut raw = Map::new();
            raw.insert("role".into(), json!("user"));
            if let Some(content) = entry.get("content") {
                raw.insert("content".into(), content.clone());
            }
            messages.extend(message_of(
                Some(&Value::Object(raw)),
                entry.get("timestamp"),
            ));
            continue;
        }
        let kind = text("type");
        if !matches!(kind, Some("user" | "assistant"))
            || entry.get("isSidechain") == Some(&Value::Bool(true))
            || entry.get("isMeta") == Some(&Value::Bool(true))
        {
            continue;
        }
        messages.extend(message_of(entry.get("message"), entry.get("timestamp")));
    }
    Some(messages)
}

/// Codex's messageIn per line, the user messages before its first turn_context (its startup
/// AGENTS and environment) left out; `None` when unsure.
pub(crate) fn codex_messages(lines: &[String]) -> Option<Vec<Message>> {
    let mut read = Vec::new();
    let mut first_turn = None;
    for (index, line) in lines.iter().enumerate() {
        let entry = parsed(line)?;
        if first_turn.is_none()
            && line.contains("turn_context")
            && entry.as_ref().and_then(|e| e.get("type")) == Some(&json!("turn_context"))
        {
            first_turn = Some(index);
        }
        let message = entry.as_ref().and_then(|e| {
            let payload = e.get("payload")?;
            (e.get("type") == Some(&json!("response_item"))
                && payload.get("type") == Some(&json!("message")))
            .then(|| message_of(Some(payload), e.get("timestamp")))?
        });
        read.push(message);
    }
    Some(
        read.into_iter()
            .enumerate()
            .filter_map(|(index, m)| {
                let m = m?;
                let early = first_turn.is_none_or(|t| index < t);
                (!(m.role == "user" && early)).then_some(m)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_fold_and_codex_drops_startup_user_lines() {
        assert_eq!(spaced("a \n\t b"), "a b");
        let lines: Vec<String> = [
            r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"AGENTS"}]}}"#,
            r#"{"type":"turn_context"}"#,
            r#"{"type":"response_item","timestamp":"t","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"hi"}]}}"#,
        ]
        .map(str::to_owned)
        .to_vec();
        let m = codex_messages(&lines).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].text, "hi");
        assert_eq!(m[0].at.as_deref(), Some("t"));
    }
}
