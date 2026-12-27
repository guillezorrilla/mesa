//! Find across one session's saved chat without increasing the live watch window.
use serde_json::{Value, json};

use crate::cli::dispatch::Call;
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
    Ok(page(messages, query, before))
}

/// Keep the cursor in the Mac's oldest-first order so newly appended turns do not shift it.
fn page(messages: &[Value], query: &str, before: Option<usize>) -> Value {
    let needle = query.to_lowercase();
    let end = before.unwrap_or(messages.len()).min(messages.len());
    let mut hits = Vec::new();
    let mut cursor = None;
    let mut result = json!({});
    for (index, message) in messages[..end].iter().enumerate().rev() {
        let Some(from @ ("agent" | "you" | "steps" | "command")) = message["from"].as_str() else {
            continue;
        };
        let text = words(message);
        let Some(at) = text.to_lowercase().find(&needle) else {
            continue;
        };
        if hits.len() == PAGE {
            result["before"] = json!(cursor);
            break;
        }
        let at_time = message["at"].as_str().filter(|s| s.len() <= 64);
        let (text, clipped) = excerpt(&text, at);
        hits.push(json!({"from":from,"at":at_time,"text":text,"clipped":clipped}));
        cursor = Some(index);
    }
    result["hits"] = Value::Array(hits);
    result
}

/// The same message fields as desktop Chat's rowText, including folded work.
fn words(message: &Value) -> String {
    let mut parts = Vec::new();
    parts.extend(message["text"].as_str());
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

fn excerpt(text: &str, at: usize) -> (String, bool) {
    if text.chars().nth(CHARS).is_none() {
        return (text.to_owned(), false);
    }
    // The lowercase byte offset may not even be a character boundary in the original.
    let mut bytes = 0;
    let position = text
        .chars()
        .take_while(|c| {
            bytes += c.to_lowercase().map(char::len_utf8).sum::<usize>();
            bytes <= at
        })
        .count();
    let skip = position
        .saturating_sub(CHARS / 2)
        .min(text.chars().count() - (CHARS - 3));
    let start = text.char_indices().nth(skip).unwrap().0;
    (snippet(text, start, CHARS).0, true)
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
        let first = page(&messages, "Harbor", None);
        assert_eq!(first["hits"][0]["text"], "harbor 31");
        assert_eq!(first["before"], 19);
        messages.push(json!({"from":"you","text":"Harbor"}));
        let next = page(&messages, "Harbor", Some(19));
        assert_eq!(next["hits"][0]["text"], "harbor 16");
        assert_eq!(next["before"], 4);
        let last = page(&messages, "Harbor", Some(4));
        assert!(last.get("before").is_none());
        let hit = &last["hits"][2];
        assert_eq!(hit["clipped"], true);
        let text = hit["text"].as_str().unwrap();
        assert!(text.ends_with("HARBOR") && text.chars().count() <= CHARS);
        assert_eq!(
            last["hits"][3],
            json!({"from":"steps","at":null,"text":"+Harbor","clipped":false})
        );
    }
}
