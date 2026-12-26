//! My Pending drafts on Bitbucket posted, in the order their answers need.

use serde_json::{Map, Value};

use crate::prs::drafts::input::DraftInput;
use crate::prs::reach::failure::ReadFailure;

/// `publishBitbucket`: each of my pending `drafts` posted again (summary, inline, then replies,
/// each after the draft it answers), and its pending copy deleted; the id each is posted under.
pub(crate) fn publish_bitbucket(
    repo: &str,
    number: f64,
    drafts: Vec<Value>,
) -> Result<Map<String, Value>, ReadFailure> {
    let drafts = posting_order(drafts);
    let mut posted_as: Map<String, Value> = Map::new();
    let total = drafts.len();
    let stopped = |published: usize, step: String, (code, detail): ReadFailure| -> ReadFailure {
        let detail = match detail {
            Some(d) if !d.is_empty() => {
                format!("{published} of {total} drafts posted; {step} failed: {d}")
            }
            _ => format!("{published} of {total} drafts posted; {step} failed"),
        };
        (code, Some(detail))
    };
    for d in &drafts {
        let id = d["id"].as_str().unwrap_or_default();
        let reply = d["replyTo"].as_str().map(|r| {
            posted_as
                .get(r)
                .and_then(Value::as_str)
                .unwrap_or(r)
                .to_owned()
        });
        let text = d["body"].as_str().unwrap_or_default();
        let input = DraftInput::again(d, text, reply.as_deref());
        let made = crate::prs::drafts::bitbucket::create_comment(repo, number, &input, false)
            .map_err(|f| stopped(posted_as.len(), format!("posting draft {id}"), f))?;
        posted_as.insert(id.to_owned(), made["id"].clone());
        crate::prs::drafts::bitbucket::delete_comment(repo, number, id).map_err(|f| {
            stopped(
                posted_as.len(),
                format!("deleting the pending copy of {id}"),
                f,
            )
        })?;
    }
    Ok(posted_as)
}

/// `postingOrder`: the summary, then inline comments, then replies, deeper ones later.
pub(crate) fn posting_order(drafts: Vec<Value>) -> Vec<Value> {
    let by_id: Map<String, Value> = drafts
        .iter()
        .filter_map(|d| Some((d["id"].as_str()?.to_owned(), d.clone())))
        .collect();
    let depth = |d: &Value| {
        let mut n = 0;
        let mut up = d["replyTo"].as_str().and_then(|r| by_id.get(r));
        while let Some(u) = up {
            if n >= 100 {
                break;
            }
            n += 1;
            up = u["replyTo"].as_str().and_then(|r| by_id.get(r));
        }
        n
    };
    let rank = |d: &Value| {
        if d["replyTo"].as_str().is_some() {
            2 + depth(d)
        } else if d["path"].is_null() {
            0
        } else {
            1
        }
    };
    let mut sorted = drafts.clone();
    sorted.sort_by_key(rank);
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_summary_goes_first_then_inline_then_replies_after_what_they_answer() {
        let drafts = vec![
            json!({"id": "3", "path": "a", "replyTo": "2"}),
            json!({"id": "2", "path": "a", "line": 1}),
            json!({"id": "4", "path": null, "replyTo": "3"}),
            json!({"id": "1", "path": null}),
        ];
        let ids: Vec<String> = posting_order(drafts)
            .iter()
            .map(|d| d["id"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(ids, ["1", "2", "3", "4"]);
    }
}
