//! Keep the phone's session detail and terminal output inside one mailbox message.
use crate::shared::formats::js_json::compact;
use serde_json::{Value, json};

// The 600 KiB mailbox carries a watched detail and a terminal's separate output
// together. Leave room for their envelope, including on a phone that needs both tails.
const OUTPUT: usize = 64 << 10;
const DETAIL: usize = 420 << 10;
const REPLIES: usize = 256 << 10;
const OMITTED: &str = "[Earlier text on the Mac]";

/// Shorten display text only, never an id or an editable queued message. One input byte
/// costs at most six JSON bytes (a control character). Keep the end at a UTF-8 boundary.
fn shorten(value: &mut Value, limit: usize) {
    let Some(text) = value.as_str() else { return };
    if text.len() <= limit && compact(value).len() <= limit {
        return;
    }
    *value = excerpt(text, limit);
}

fn excerpt(text: &str, limit: usize) -> Value {
    let keep = (limit - OMITTED.len() - 3) / 6;
    let start = text.ceil_char_boundary(text.len().saturating_sub(keep));
    json!(format!("{OMITTED} {}", &text[start..]))
}

/// A Structured tool's input and output travel separately from the chat on tap.
pub(super) fn opened_step(mut step: Value) -> Value {
    shorten(&mut step["text"], DETAIL / 2);
    if let Some(input) = step.get_mut("input") {
        shorten(input, DETAIL / 2);
    }
    step
}

/// Keep a contiguous window so a step's counts of newer messages remain valid.
fn keep_first(items: &mut Vec<Value>, mut bytes: usize) -> bool {
    for (i, item) in items.iter().enumerate() {
        let Some(left) = bytes.checked_sub(compact(item).len() + 1) else {
            items.truncate(i);
            return true;
        };
        bytes = left;
    }
    false
}

pub(super) fn lines(mut lines: Value) -> Value {
    if let Some(items) = lines.as_array_mut() {
        // A short trailing line must not hide the end of the previous, very long one.
        // Reserve a little room for the omission notice when the next line won't fit.
        let mut bytes = OUTPUT - 32;
        for i in (0..items.len()).rev() {
            let line = items[i].as_str().unwrap_or_default();
            if line.len() <= bytes
                && let Some(left) = bytes.checked_sub(compact(&items[i]).len() + 1)
            {
                bytes = left;
                continue;
            }
            items[i] = excerpt(line, bytes + 32);
            items.drain(..i);
            break;
        }
    }
    lines
}

/// A single turn can exceed the whole window. Keep its identity and show the last
/// text as prose, so a partial code block is never presented as a copyable command.
fn fit_newest(reply: &mut Value) {
    if let Some(footer) = reply.get("footer")
        && compact(footer).len() > 4 << 10
    {
        reply.as_object_mut().unwrap().remove("footer");
    }
    if compact(reply).len() > REPLIES
        && let Some(last) = reply["segments"].as_array().and_then(|s| s.last())
    {
        let text = excerpt(last["text"].as_str().unwrap_or_default(), REPLIES / 2);
        reply["segments"] = json!([{"text":text,"code":false}]);
    }
}

pub(super) fn detail(mut detail: Value) -> Value {
    if compact(&detail).len() <= DETAIL {
        return detail;
    }

    // Leave the normal case untouched. On overflow budget each variable-sized list
    // separately, keeping newest replies and steps, and the queue in delivery order.
    shorten(&mut detail["goal"], 8 << 10);
    shorten(&mut detail["row"]["title"], 8 << 10);
    if let Some(queued) = detail["queued"].as_array_mut() {
        let count = queued.len();
        if keep_first(queued, 64 << 10) {
            detail["row"]["queued"] = json!(count);
        }
    }
    if let Some(replies) = detail["replies"].as_array_mut() {
        if let Some(newest) = replies.first_mut() {
            fit_newest(newest);
        }
        if keep_first(replies, REPLIES) {
            detail["more"] = json!(true);
        }
    }
    let count = detail["replies"].as_array().map_or(0, Vec::len);
    let current = detail["current"].clone();
    if let Some(steps) = detail["steps"].as_array_mut() {
        steps.retain(|s| {
            s["newerMessages"]
                .as_u64()
                .is_none_or(|n| n <= count as u64)
        });
        for step in &mut *steps {
            for key in ["path", "name", "line", "target"] {
                if let Some(value) = step.get_mut(key) {
                    shorten(value, 4 << 10);
                }
            }
        }
        keep_first(steps, 64 << 10);
        if !steps.iter().any(|step| step["id"] == current) {
            detail.as_object_mut().unwrap().remove("current");
        }
    }
    detail
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phone::protocol::message::split_parts;

    #[test]
    fn phone_detail_large_log_line_fits_even_with_terminal_output() {
        let log = json!([format!("{} finish", "x".repeat(2_500_000))]);
        let mut session = super::super::session_response(
            &json!({"id":"s","agent":"terminal"}),
            json!({}),
            5,
            false,
        );
        session["tail"] = lines(log.clone());
        session["queued"] = json!([]);
        let detail = detail(session);
        let reply = json!({"kind":"response","id":"r","result":detail});
        split_parts("r", &compact(&reply)).unwrap();
        let output = lines(json!(["earlier", log[0], "last"]));
        let watch = json!({"kind":"update","rows":[],"order":[],"gone":[],"watched":[{"id":"s","detail":detail,"output":output}]});
        split_parts("w", &compact(&watch)).unwrap();
        assert!(output[0].as_str().unwrap().starts_with(OMITTED));
        assert!(output[0].as_str().unwrap().ends_with(" finish"));
        assert_eq!(output[1], "last");
    }

    #[test]
    fn phone_detail_large_chat_preserves_latest_text_and_placement() {
        let huge = "\0🦀".repeat(100_000);
        let read = json!({
            "rows":[{"revision":"new","text":format!("{huge} done")},{"revision":"old","text":huge}],
            "steps":[{"id":"work","type":"edit","newer":0,"newerMessages":0,"path":huge,
                "added":1,"removed":0,"status":"running"}],
            "current":"work",
        });
        let mut session = super::super::session_response(
            &json!({"id":"s","agent":"codex","kind":"interactive"}),
            read,
            5,
            true,
        );
        session["tail"] = json!([]);
        session["queued"] = json!([]);
        let detail = detail(session);
        let watch = json!({"kind":"update","rows":[],"order":[],"gone":[],"watched":[{"id":"s","detail":detail}]});
        split_parts("w", &compact(&watch)).unwrap();
        assert_eq!(detail["photos"], true);
        assert!(detail.get("settings").is_none());
        assert_eq!(detail["more"], true);
        assert_eq!(detail["replies"][0]["id"], "new");
        assert_eq!(detail["replies"].as_array().unwrap().len(), 1);
        assert!(
            detail["replies"][0]["segments"][0]["text"]
                .as_str()
                .unwrap()
                .starts_with(OMITTED)
        );
        assert!(
            detail["replies"][0]["segments"][0]["text"]
                .as_str()
                .unwrap()
                .ends_with(" done")
        );
        assert_eq!(detail["steps"][0]["id"], "work");
        assert_eq!(detail["current"], "work");
        let step = opened_step(json!({"input":huge,"text":huge}));
        split_parts("s", &compact(&step)).unwrap();
    }
}
