//! What happened on a Bitbucket pull request, as `twg` lists it, and the verdicts it puts beside the
//! words sent with them: no comment there names the approval or change request it came with.

use serde_json::{Value, json};

use super::PrRead;
use crate::prs::list::pr::last_word;
use crate::prs::reach::bitbucket::twg;
use crate::prs::reach::fields::user;
use crate::shared::formats::js_json::number_text;
use crate::shared::formats::schema::iso_offset_ms;

/// How far apart a verdict and the words sent with it are at most.
/// shortcut: words written by hand within these two minutes count too.
const SAME_REVIEW_MS: i64 = 120_000;

/// The events of a pull request, newest first; none when nobody reviewed it and I wrote nothing on it,
/// or it cannot be read.
/// shortcut: the newest 100 events; page through them when a review is further back.
pub(super) fn activity(repo: &str, number: f64, read: &PrRead) -> Vec<Value> {
    if read.pr.reviews.is_empty() && last_word(&read.pr, &read.me).is_none() {
        return Vec::new();
    }
    let n = number_text(number);
    let of = ["bitbucket", "pull-requests", "activity", &n];
    let events = twg(&[&of[..], &["--limit", "100", "--repo", repo]].concat());
    events
        .ok()
        .and_then(|events| events.as_array().cloned())
        .unwrap_or_default()
}

/// Puts each verdict of `events` beside that person's words in `conversation` nearest to it in time.
pub(super) fn put_verdicts(conversation: &mut [Value], events: &[Value], me: &str) {
    let ms = |at: &Value| at.as_str().and_then(iso_offset_ms);
    // An answer to someone is not the words of a review.
    let replies: Vec<_> = events
        .iter()
        .map(|event| &event["comment"])
        .filter(|said| said["parent"].is_object())
        .map(|said| ms(&said["created_on"]))
        .collect();
    for event in events.iter().rev() {
        let decided = [("approval", "approved"), ("changes_requested", "changes")]
            .into_iter()
            .find(|(key, _)| event[key].is_object());
        let Some((key, verdict)) = decided else {
            continue;
        };
        let (by, at) = (&event[key]["user"], ms(&event[key]["date"]));
        let mine = user(by).as_deref() == Some(me);
        let words = conversation
            .iter_mut()
            .filter(|said| said["mine"] == mine && said["author"] == by["display_name"])
            .filter_map(|said| {
                let when = ms(&said["at"]).filter(|when| !replies.contains(&Some(*when)))?;
                Some(((when - at?).abs(), said))
            })
            .min_by_key(|(apart, _)| *apart);
        if let Some((_, said)) = words.filter(|(apart, _)| *apart <= SAME_REVIEW_MS) {
            said["verdict"] = json!(verdict);
        }
    }
}
