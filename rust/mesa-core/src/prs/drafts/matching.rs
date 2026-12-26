//! Which of my drafts on the provider each finding is, by its id or its words.

use serde_json::Value;

use crate::prs::drafts::place::is_summary;

/// The review summary `draft` without the words of the rows `at`, and those whose words were in it;
/// none for another draft, or when an agent's words are no longer in it as they were.
pub(crate) fn cut(rows: &[Value], draft: &Value, at: &[usize]) -> Option<(String, Vec<usize>)> {
    if !is_summary(draft["id"].as_str()?) {
        return None;
    }
    let (mut said, mut cut) = (plain(&draft["body"]), Vec::new());
    for i in at {
        let words = plain(&rows[*i]["body"]);
        match paragraphs(&said, &words) {
            Some(from) => {
                let parts = [
                    said[..from].trim_end(),
                    said[from + words.len()..].trim_start(),
                ];
                let parts: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
                said = parts.join("\n\n");
                cut.push(*i);
            }
            // It never got there: another try of the same words did.
            None if rows[*i]["id"].is_null() => {}
            None => return None,
        }
    }
    Some((said, cut))
}

/// The rows that are each of `drafts`. A row with an id is that draft; one whose answer never came is
/// the first draft with its words that no row names, and only that one.
pub(crate) fn claims(rows: &[Value], drafts: &[Value]) -> Vec<Vec<usize>> {
    let mut claims: Vec<Vec<usize>> = drafts
        .iter()
        .map(|d| (0..rows.len()).filter(|i| names(&rows[*i], d)).collect())
        .collect();
    for (i, row) in rows.iter().enumerate().filter(|(_, r)| r["id"].is_null()) {
        let words = plain(&row["body"]);
        let theirs = drafts.iter().zip(&claims).position(|(d, claimed)| {
            let general = d["path"].is_null() && d["replyTo"].is_null();
            let said = plain(&d["body"]);
            (row["general"].is_null() || row["general"] == general)
                && match is_summary(d["id"].as_str().unwrap_or_default()) {
                    true => paragraphs(&said, &words).is_some(),
                    false => claimed.is_empty() && said == words,
                }
        });
        if let Some(theirs) = theirs {
            claims[theirs].push(i);
        }
    }
    claims
}

/// Whether `row` has the id of the draft `d`. GitHub has one summary for a whole review, so mine and
/// an agent's can be in one draft: a held row is that draft only while its words are in it.
fn names(row: &Value, d: &Value) -> bool {
    let there = || paragraphs(&plain(&d["body"]), &plain(&row["body"])).is_some();
    let summary = is_summary(d["id"].as_str().unwrap_or_default());
    row["id"] == d["id"] && (!summary || row["held"] != true || there())
}

/// Where `words` are in `said` as paragraphs of their own, the last time they are.
fn paragraphs(said: &str, words: &str) -> Option<usize> {
    said.rmatch_indices(words).map(|(at, _)| at).find(|at| {
        let (before, after) = (&said[..*at], &said[at + words.len()..]);
        (before.is_empty() || before.ends_with("\n\n"))
            && (after.is_empty() || after.starts_with("\n\n"))
    })
}

/// A body to compare, as a provider can trim it and change its line ends.
fn plain(body: &Value) -> String {
    let body = body.as_str().unwrap_or_default().replace("\r\n", "\n");
    body.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn summary(body: &str) -> Value {
        json!({"id": "review:R1", "path": null, "body": body})
    }

    #[test]
    fn only_an_agents_own_paragraphs_come_out_of_a_summary() {
        let rows = [json!({"id": "review:R1", "body": "LGTM"})];
        let left = |body: &str| cut(&rows, &summary(body), &[0]).map(|(left, _)| left);
        let mine = "Not LGTM yet";
        assert_eq!(left(&format!("{mine}\n\nLGTM")).as_deref(), Some(mine));
        assert_eq!(left("LGTM\r\n").as_deref(), Some(""));
        // Changed since: nothing tells whose words these are.
        assert_eq!(left("LGTM, mostly"), None);
    }

    #[test]
    fn a_write_that_never_answered_is_one_draft_alone() {
        let lost = json!({"id": null, "general": false, "body": "Round once"});
        let known = json!({"id": "c2", "body": "Round once"});
        let draft = |id: &str| json!({"id": id, "path": "a.rs", "body": "Round once"});
        let rows = [lost, known];
        let two = [draft("c1"), draft("c2"), draft("c3")];
        assert_eq!(claims(&rows, &two), [vec![0], vec![1], vec![]]);
        // It never got there, and the same words of mine in the summary are not it.
        let mine = [draft("c2"), summary("Round once")];
        assert_eq!(claims(&rows, &mine), [vec![1], vec![]]);
    }
}
