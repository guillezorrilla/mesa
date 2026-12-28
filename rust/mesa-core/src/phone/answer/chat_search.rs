//! Find across one session's saved chat without increasing the live watch window.
use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::phone::protocol::rpc::js_len;
use crate::phone::serve::rows::Kept;
use crate::vault::reading::search::snippet;

// Even 15 excerpts of entirely JSON-escaped control characters fit the 600 KiB mailbox.
const PAGE: usize = 15;
const CHARS: usize = 1800;

pub(super) fn search(
    call: &Call,
    kept: &Kept,
    id: &str,
    query: &str,
    before: Option<usize>,
    offset: Option<usize>,
) -> Result<Value, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("Enter text to find in chat.".into());
    }
    if super::managed_row(call, kept, id)?["agent"] == "terminal" {
        return Err("This session is a terminal.".into());
    }
    let chat = super::command(call, &["chat", "--count=all"], &[id])?;
    if let Some(reason) = chat["unavailable"].as_str() {
        return Err(reason.into());
    }
    let messages = chat["messages"].as_array().ok_or("Could not read chat.")?;
    Ok(page(messages, query, before, offset))
}

/// Keep the cursor in the Mac's oldest-first order so newly appended turns do not shift it.
fn page(messages: &[Value], query: &str, before: Option<usize>, offset: Option<usize>) -> Value {
    let needle = query.to_lowercase();
    let end = before.unwrap_or(messages.len()).min(messages.len());
    let mut hits = Vec::new();
    let mut cursor = None;
    let mut result = json!({});
    'messages: for (index, message) in messages[..end].iter().enumerate().rev() {
        let Some(from @ ("agent" | "you" | "steps" | "command")) = message["from"].as_str() else {
            continue;
        };
        let text = words(message);
        let start = if before == Some(index + 1) {
            offset.unwrap_or(0)
        } else {
            0
        };
        let at_time = message["at"].as_str().filter(|s| s.len() <= 64);
        for (position, mut hit) in passages(&text, &text.to_lowercase(), &needle, start) {
            if hits.len() == PAGE {
                if cursor == Some(index) {
                    // Resume this message at the first match outside the last excerpt.
                    result["before"] = json!(index + 1);
                    result["offset"] = json!(position);
                } else {
                    result["before"] = json!(cursor);
                }
                break 'messages;
            }
            hit["from"] = json!(from);
            hit["at"] = json!(at_time);
            hits.push(hit);
            cursor = Some(index);
        }
    }
    result["hits"] = Value::Array(hits);
    result
}

/// The same message fields as desktop Chat's rowText, including folded work.
fn words(message: &Value) -> String {
    let mut parts = Vec::new();
    if message["text"].is_string() {
        parts.push(super::detail::visible_text(message));
    }
    parts.extend(message["output"].as_str());
    for step in message["steps"].as_array().into_iter().flatten() {
        parts.extend(step["thinking"].as_str().or_else(|| step["line"].as_str()));
        parts.extend(step["input"].as_str());
        parts.extend(step["output"].as_str());
        if let Some(hunk) = step["hunk"].as_array() {
            parts.extend(hunk.iter().filter_map(Value::as_str));
        }
    }
    parts.join("\n")
}

/// Map lowercase matches back to the original characters in one pass, even when a
/// character expands in lowercase. A match crossing a clipped edge needs its own excerpt.
fn passages(
    text: &str,
    lower: &str,
    needle: &str,
    offset: usize,
) -> impl Iterator<Item = (usize, Value)> {
    let mut chars = text.char_indices().enumerate();
    let mut folded_end = 0;
    let mut covered = 0;
    let lower_len = |c: char| c.to_lowercase().map(char::len_utf8).sum::<usize>();
    lower.match_indices(needle).filter_map(move |(at, _)| {
        if at + needle.len() <= covered {
            return None;
        }
        let (position, (byte, c)) = chars.find(|(_, (_, c))| {
            folded_end += lower_len(*c);
            folded_end > at
        })?;
        if position < offset {
            return None;
        }
        let base = if text.chars().nth(CHARS).is_none() {
            0
        } else {
            text[..byte]
                .char_indices()
                .rev()
                .nth(CHARS / 2 - 1)
                .map_or(0, |(i, _)| i)
        };
        let (excerpt, _, complete) = snippet(text, base, CHARS);
        let prefix = if base > 0 { 3 } else { 0 };
        let folded_start = folded_end - lower_len(c);
        if complete {
            covered = lower.len();
        } else {
            let room = CHARS - 3 - prefix;
            let past = position.min(CHARS / 2);
            covered = folded_start
                + text[byte..]
                    .chars()
                    .take(room - past)
                    .map(lower_len)
                    .sum::<usize>();
        }
        // Phone slices the original excerpt in UTF-16. Searching the clipped text
        // again could highlight the leading dots or a match from the previous hit.
        let start = prefix + js_len(&text[base..byte]);
        let mut end = start;
        let mut folded = folded_start;
        for ch in text[byte..].chars() {
            end += ch.len_utf16();
            folded += lower_len(ch);
            if folded >= at + needle.len() {
                break;
            }
        }
        Some((
            position,
            json!({
                "text":excerpt, "clipped":base > 0 || !complete, "start":start, "end":end
            }),
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_search_finds_older_work_and_pages_past_new_replies() {
        let mut messages = vec![
            json!({"from":"steps","steps":[{"hunk":["+Harbor"]}]}),
            json!({"from":"command","output":format!("{}HARBOR", "İ🚢".repeat(2400))}),
        ];
        for n in 0..32 {
            messages.push(json!({"from":"agent","text":format!("harbor {n}")}));
        }
        let first = page(&messages, "Harbor", None, None);
        assert_eq!(first["hits"][0]["text"], "harbor 31");
        assert_eq!(first["before"], 19);
        messages.push(json!({"from":"you","text":"Harbor"}));
        let next = page(&messages, "Harbor", Some(19), None);
        assert_eq!(next["hits"][0]["text"], "harbor 16");
        assert_eq!(next["before"], 4);
        let last = page(&messages, "Harbor", Some(4), None);
        assert!(last.get("before").is_none());
        let hit = &last["hits"][2];
        assert_eq!(hit["clipped"], true);
        let text = hit["text"].as_str().unwrap();
        assert!(text.ends_with("HARBOR") && text.chars().count() <= CHARS);
        assert_eq!(
            last["hits"][3],
            json!({"from":"steps","at":null,"text":"+Harbor","clipped":false,"start":1,"end":7})
        );

        let work: String = (0..=PAGE)
            .map(|i| format!("Harbor {i} Harbor {}", "İ🚢".repeat(CHARS)))
            .collect();
        let mut messages = vec![json!({"from":"steps","steps":[{"output":work}]})];
        let first = page(&messages, "harbor", None, None);
        assert_eq!(first["hits"].as_array().unwrap().len(), PAGE);
        assert_eq!(first["before"], 1);
        let offset = first["offset"].as_u64().unwrap() as usize;
        messages.push(json!({"from":"you","text":"Harbor"}));
        let last = page(&messages, "harbor", Some(1), Some(offset));
        assert_eq!(last["hits"].as_array().unwrap().len(), 1);
        assert!(
            last["hits"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Harbor 15")
        );
        assert!(last.get("before").is_none());

        let text = format!("...{}...{}...end", "🚢".repeat(1650), "🚢".repeat(150));
        let result = page(&[json!({"from":"agent","text":text})], "...", None, None);
        let second = &result["hits"][1];
        let excerpt = second["text"].as_str().unwrap();
        assert_eq!(excerpt.matches("...").count(), 3);
        let start = js_len(&excerpt[..excerpt.rfind("...").unwrap()]);
        assert_eq!(second["start"], start);
        assert_eq!(second["end"], start + 3);
        let expanded = page(
            &[json!({"from":"you","text":"🚢İ🚢"})],
            "i\u{307}🚢",
            None,
            None,
        );
        assert_eq!(expanded["hits"][0]["start"], 2);
        assert_eq!(expanded["hits"][0]["end"], 5);
    }
}
