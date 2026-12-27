//! Keep the phone's session detail and terminal output inside one mailbox message.
use crate::shared::formats::js_json::compact;
use serde_json::{Value, json};

// The 600 KiB mailbox carries a watched detail and a terminal's separate output
// together. Even with both tails, keep 24 KiB for ids, row metadata and the envelope.
const OUTPUT: usize = 64 << 10;
const CONVERSATION: usize = 384 << 10;
const STEPS: usize = 48 << 10;
const STEP_FIELD: usize = 210 << 10;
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
    shorten(&mut step["text"], STEP_FIELD);
    if let Some(input) = step.get_mut("input") {
        shorten(input, STEP_FIELD);
    }
    step
}

/// Keep a contiguous window so a step's counts of newer messages remain valid.
fn keep_first(items: &mut Vec<Value>, bytes: &mut usize) -> bool {
    for (i, item) in items.iter().enumerate() {
        let Some(left) = bytes.checked_sub(compact(item).len() + 1) else {
            items.truncate(i);
            return true;
        };
        *bytes = left;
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
fn fit_newest(reply: &mut Value, bytes: usize) {
    if compact(reply).len() <= bytes {
        return;
    }
    if let Some(footer) = reply.get("footer")
        && compact(footer).len() > 4 << 10
    {
        reply.as_object_mut().unwrap().remove("footer");
    }
    if compact(reply).len() > bytes
        && let Some(last) = reply["segments"].as_array().and_then(|s| s.last())
    {
        let text = excerpt(last["text"].as_str().unwrap_or_default(), bytes / 2);
        reply["segments"] = json!([{"text":text,"code":false}]);
    }
}

pub(super) fn detail(mut detail: Value) -> Value {
    // The same queue and newest replies get the same space at every page size.
    // Editable messages take priority, leaving space for one live reply preview.
    shorten(&mut detail["goal"], 8 << 10);
    shorten(&mut detail["row"]["title"], 8 << 10);
    let preview = if detail["replies"][0].is_null() {
        0
    } else {
        32 << 10
    };
    let mut bytes = CONVERSATION - preview;
    if let Some(queued) = detail["queued"].as_array_mut() {
        let count = queued.len();
        if keep_first(queued, &mut bytes) {
            detail["row"]["queued"] = json!(count);
        }
    }
    bytes += preview;
    if let Some(replies) = detail["replies"].as_array_mut() {
        if let Some(newest) = replies.first_mut() {
            fit_newest(newest, bytes);
        }
        if keep_first(replies, &mut bytes) {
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
        let mut step_bytes = STEPS;
        keep_first(steps, &mut step_bytes);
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
            &json!({"id":"s","agent":"codex","kind":"interactive","alive":true}),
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

        // Asking for ten more replies cannot shrink the first ten already visible.
        let rows: Vec<_> = (0..20)
            .map(|i| json!({"revision":i.to_string(),"text":"a".repeat(35 << 10)}))
            .collect();
        let page = |count, drafts: usize| {
            let mut session = super::super::session_response(
                &json!({"id":"s","agent":"codex"}),
                json!({"rows":rows}),
                count,
                true,
            );
            session["tail"] = json!([]);
            session["queued"] = Value::Array((0..drafts).map(|i| json!({
                "id":i.to_string(),"text":"q".repeat(17 << 10),"at":"2026-01-01T00:00:00.000Z"
            })).collect());
            super::detail(session)
        };
        let first = page(10, 0);
        let next = page(20, 0);
        assert_eq!(first["replies"].as_array().unwrap().len(), 10);
        assert!(
            next["replies"]
                .as_array()
                .unwrap()
                .starts_with(first["replies"].as_array().unwrap())
        );
        let queued = page(20, 6);
        assert_eq!(queued["queued"].as_array().unwrap().len(), 6);
        assert_eq!(
            queued["queued"][5]["text"].as_str().unwrap().len(),
            17 << 10
        );
        let overflow = page(20, 30);
        assert_eq!(overflow["row"]["queued"], 30);
        assert!(overflow["queued"].as_array().unwrap().len() < 30);
        assert_eq!(overflow["replies"][0]["id"], "0");
        split_parts("q", &compact(&overflow)).unwrap();
    }
}
