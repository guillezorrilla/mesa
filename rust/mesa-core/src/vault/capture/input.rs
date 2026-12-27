//! vault/capture/input.ts `captureInput`: what a vault-capture run about a session reads on
//! stdin, which session it is, then its conversation's messages newer than its last capture's
//! mark, read from its agent's transcript (agents/reading/turns.rs's readers).

use std::path::Path;

use serde_json::Value;

use crate::agents::reading::turns::Message;
use crate::vault::map::clip;

/// CONVERSATION_CHARS, in UTF-16 units as JS counts a string.
const CONVERSATION_CHARS: usize = 100_000;

/// The run's stdin, the newest message time in it, and how many messages are newer than the mark.
pub struct Input {
    pub text: String,
    pub up_to: Option<String>,
    pub count: usize,
}

/// A message's time, epoch ms; `Some(None)` for none, `None` for one Date.parse reads here unsure.
fn time_of(m: &Message) -> Option<Option<i64>> {
    match &m.at {
        None => Some(None),
        Some(at) => crate::shared::formats::schema::iso_ms(at).map(Some),
    }
}

/// `newMessages`: the transcript's messages after `through`, oldest first; `None` when unsure.
fn new_messages(home: &str, about: &Value, through: Option<&str>) -> Option<Vec<Message>> {
    let agent = about["agent"].as_str()?;
    let Some(id) = about["agentSessionId"].as_str() else {
        return Some(Vec::new());
    };
    if agent == "terminal" {
        return Some(Vec::new());
    }
    let Some(file) = crate::sessions::native::conversation_search::transcript(home, agent, id)?
    else {
        return Some(Vec::new());
    };
    let read =
        |lines: &[String]| Some(crate::agents::reading::turns::turns(lines, agent, false)?.0);
    let mark = match through {
        Some(t) => Some(crate::shared::formats::schema::iso_ms(t)?),
        None => None,
    };
    let (lines, truncated) = crate::agents::reading::turns::tail_lines(&file).ok()?;
    let mut messages = read(&lines)?;
    let first_at = match messages.first() {
        Some(m) => time_of(m)?,
        None => None,
    };
    let reaches = matches!((mark, first_at), (Some(mark), Some(at)) if at <= mark);
    if truncated && !reaches {
        messages = read(&whole_lines(&file)?)?;
    }
    // These arrive as user messages in native transcripts, but no person sent them.
    messages.retain(|m| {
        let text = m.text.trim_start();
        m.role != "user"
            || !(text.starts_with(crate::reports::prompt::NEWS)
                || crate::sessions::input::send::relayed(text))
    });
    let Some(mark) = mark else {
        return Some(messages);
    };
    let mut kept = Vec::new();
    for m in messages {
        if time_of(&m)?.unwrap_or(mark) > mark {
            kept.push(m);
        }
    }
    Some(kept)
}

/// liveTail with no byte limit: every line, a last one with no newline kept.
fn whole_lines(file: &Path) -> Option<Vec<String>> {
    let bytes = std::fs::read(file).ok()?;
    let mut parts: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
    let last = parts.pop().unwrap_or_default();
    let mut lines: Vec<String> = parts
        .iter()
        .map(|l| String::from_utf8_lossy(l).into_owned())
        .collect();
    if !last.is_empty() {
        lines.push(String::from_utf8_lossy(last).into_owned());
    }
    Some(lines)
}

/// `captureInput` of session `about` past `through`: `Some(None)` when no message is newer or no
/// transcript is here, `None` when this port is unsure.
pub fn input(
    home: &str,
    secrets: &[String],
    about: &Value,
    through: Option<&str>,
) -> Option<Option<Input>> {
    let messages = new_messages(home, about, through)?;
    let mut lines = Vec::new();
    let mut newest: Option<i64> = None;
    let mut room = CONVERSATION_CHARS;
    for m in &messages {
        let line = format!(
            "[{}] {}",
            m.role,
            crate::shared::formats::schema::js_trim(&m.text)
        );
        let length = line.encode_utf16().count();
        let fits = length <= room;
        if !fits && !lines.is_empty() {
            break;
        }
        lines.push(if fits { line } else { clip(&line, room) });
        if let Some(at) = time_of(m)? {
            newest = Some(newest.map_or(at, |n| n.max(at)));
        }
        if !fits {
            break;
        }
        room -= length + 1;
    }
    if lines.is_empty() {
        return Some(None);
    }
    let text = |k: &str| about[k].as_str();
    let ended = text("endedAt")
        .map(|e| format!(", ended {e}"))
        .unwrap_or_default();
    let mut all = vec![format!(
        "Mesa session {} on {}, started {}{ended}.",
        text("id")?,
        text("project")?,
        text("startedAt")?
    )];
    if let Some(goal) = text("goal").filter(|g| !g.is_empty()) {
        all.push(format!("Its goal: {goal}"));
    }
    let since = if through.is_some() {
        " since its last capture"
    } else {
        ""
    };
    all.push(format!(
        "Its conversation{since}, the oldest {} of {} messages:",
        lines.len(),
        messages.len()
    ));
    all.push(String::new());
    all.extend(lines);
    all.push(String::new());
    Some(Some(Input {
        text: crate::shared::text::redact::whole(&all.join("\n"), home, secrets),
        up_to: newest.map(crate::shared::state::iso),
        count: messages.len(),
    }))
}
