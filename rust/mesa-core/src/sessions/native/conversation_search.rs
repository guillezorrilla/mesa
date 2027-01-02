//! `mesa history search` over conversations (sessions/native/search.ts `searchConversations`): the
//! messages in the last 2 MiB of each of a project's 100 newest native conversations, read as each
//! agent's transcripts read them (agents/claude/transcripts.ts, agents/codex/transcripts.ts
//! `messages`), newest message first, at most 30 hits, an excerpt that cuts a surrogate pair
//! holding its half as JS does. A line JSON.parse and serde_json might read apart is the
//! original's.

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::sessions::native::history::{Row, codex_home, env_dir, rollout_files_before, sorted};

const FILES: usize = 100;
const HITS: usize = 30;
/// The search's data, or `None` for the original.
pub fn search(rows: &[Row], total: usize, needle: &str) -> Option<Value> {
    let mut hits = Vec::new();
    let mut searched = 0;
    let mut truncated = total > FILES;
    let home = crate::profile::context::home();
    for row in rows.iter().take(FILES) {
        let Some(file) = transcript(&home, row.agent, &row.id)? else {
            continue;
        };
        let Ok((lines, cut)) = crate::agents::reading::turns::tail_lines(&file) else {
            continue;
        };
        let (messages, _) = crate::agents::reading::turns::turns(&lines, row.agent, false)?;
        truncated |= cut;
        searched += 1;
        for message in messages.iter().rev() {
            let Some(excerpt) = excerpt(&message.text, needle)? else {
                continue;
            };
            let mut hit = json!({"agent": row.agent, "id": row.id, "cwd": crate::shared::formats::js_json::held_text(&row.cwd), "role": message.role});
            if let Some(at) = &message.at {
                hit["at"] = json!(at);
            }
            hit["excerpt"] = excerpt;
            hits.push(hit);
            if hits.len() == HITS {
                return Some(data(hits, searched, true));
            }
        }
    }
    Some(data(hits, searched, truncated))
}

/// `text` around the first `needle` in it, case aside; `Some(None)` when it has none, `None` when unsure.
pub(crate) fn excerpt(text: &str, needle: &str) -> Option<Option<Value>> {
    let low: Vec<u16> = text.to_lowercase().encode_utf16().collect();
    let lower: Vec<u16> = needle.to_lowercase().encode_utf16().collect();
    let Some(index) = find(&low, &lower) else {
        return Some(None);
    };
    let text: Vec<u16> = text.encode_utf16().collect();
    let start = index.saturating_sub(70);
    let end = text.len().min(index + needle.encode_utf16().count() + 110);
    if start > end {
        return None;
    }
    // Held as js_json::text_of holds a JS string: the cut may leave half a pair.
    let body = crate::shared::formats::js_json::key_of(&text[start..end]);
    let excerpt = format!(
        "{}{}{}",
        if start > 0 { "\u{2026}" } else { "" },
        spaced(&body),
        if end < text.len() { "\u{2026}" } else { "" }
    );
    Some(Some(crate::shared::formats::js_json::held_text(&excerpt)))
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
        if crate::shared::formats::schema::is_js_space(c) {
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
    Transcripts::default().resolve(home, agent, id, None)
}

/// Reuse the rollout listing and the path checked for Slack within a single report.
#[derive(Default)]
pub(crate) struct Transcripts {
    rollouts: std::cell::OnceCell<Option<Vec<PathBuf>>>,
    paths: std::collections::HashMap<(String, String), Option<PathBuf>>,
}

impl Transcripts {
    pub(crate) fn resolve(
        &mut self,
        home: &str,
        agent: &str,
        id: &str,
        deadline: Option<std::time::Instant>,
    ) -> Option<Option<PathBuf>> {
        let key = (agent.to_owned(), id.to_owned());
        if let Some(path) = self.paths.get(&key) {
            return Some(path.clone());
        }
        let path = self.find(home, agent, id, deadline)?;
        self.paths.insert(key, path.clone());
        Some(path)
    }
    fn find(
        &self,
        home: &str,
        agent: &str,
        id: &str,
        deadline: Option<std::time::Instant>,
    ) -> Option<Option<PathBuf>> {
        if agent == "claude" {
            let transcripts = env_dir("CLAUDE_CONFIG_DIR", home, ".claude").join("projects");
            if !transcripts.exists() {
                return Some(None);
            }
            let name = format!("{id}.jsonl");
            return Some(
                sorted(&transcripts)?
                    .into_iter()
                    .take_while(|_| deadline.is_none_or(|d| std::time::Instant::now() < d))
                    .map(|e| e.path().join(&name))
                    .find(|f| f.exists()),
            );
        }
        if agent == "antigravity" {
            return Some(crate::agents::antigravity::lines::transcript(home, id));
        }
        let suffix = format!("-{id}.jsonl");
        let files = self
            .rollouts
            .get_or_init(|| rollout_files_before(&codex_home(home).join("sessions"), deadline))
            .as_ref()?;
        Some(
            files
                .iter()
                .find(|f| {
                    f.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.ends_with(&suffix))
                })
                .cloned(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_fold() {
        assert_eq!(spaced("a \n\t b"), "a b");
    }
}
