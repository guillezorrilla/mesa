//! A pull request's Review bucket for me (CONTEXT.md; prs/buckets.ts `bucketOf`).

use serde_json::{Value, json};

use crate::prs::list::pr::{Pr, last_word};

/// `bucketOf`: the PR's bucket for `me` and the evidence (`since`); `None` for a time
/// Date.parse would read apart from the ISO form.
pub fn bucket(pr: &Pr, me: &str) -> Option<(&'static str, Value)> {
    let ms = crate::shared::formats::schema::iso_offset_ms;
    let times = pr.reviews.iter().map(|r| &r.2);
    let times = times
        .chain(pr.comments.iter().map(|c| &c.1))
        .chain(&pr.commits);
    for t in times {
        ms(t)?;
    }
    // `latest`: none is -Infinity, before every time.
    let last = last_word(pr, me);
    let after = |t: &str| super::after(t, last);
    let pushed: Vec<_> = pr.commits.iter().filter(|c| after(c)).collect();
    let commits = pushed.len();
    let replies = pr
        .comments
        .iter()
        .filter(|(who, at)| who == &pr.author && after(at))
        .count();
    let mine: Vec<_> = pr.threads.iter().filter(|t| t.by == me).collect();
    let since = json!({
        "lastWord": last.map(crate::shared::state::iso),
        "commits": commits,
        "pushed": pushed.into_iter().max_by_key(|c| ms(c)),
        "replies": replies,
        "resolved": mine.iter().filter(|t| t.resolved).count(),
        "threads": mine.len(),
    });
    if pr.state != "open" {
        return Some(("done", since));
    }
    // My own asks nothing of me as a reviewer, whatever I wrote on it.
    if pr.author == me {
        return Some(("other", since));
    }
    // Array.sort by time is stable, as sort_by_key is.
    let mut my_reviews: Vec<_> = pr.reviews.iter().filter(|r| r.0 == me).collect();
    my_reviews.sort_by_key(|r| ms(&r.2));
    if pr.requested && my_reviews.is_empty() {
        return Some(("need", since));
    }
    if last.is_none() {
        return Some(("other", since));
    }
    let news = commits > 0 || replies > 0;
    if my_reviews.last().is_some_and(|r| r.1 == "approved") && !news {
        return Some(("done", since));
    }
    Some((if news { "updated" } else { "waiting" }, since))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_follow_my_last_word() {
        let node = json!({"number": 1, "title": "t", "url": "https://x/1", "headRefName": "b", "updatedAt": "2026-01-01T00:00:00Z", "state": "OPEN", "author": {"login": "a"},
            "reviewRequests": {"nodes": []}, "reviews": {"nodes": [{"author": {"login": "me"}, "state": "APPROVED", "submittedAt": "2026-01-02T00:00:00Z"}]},
            "comments": {"nodes": [{"author": {"login": "a"}, "createdAt": "2026-01-03T00:00:00Z"}]},
            "commits": {"nodes": [{"commit": {"committedDate": "2026-01-04T00:00:00Z"}}, {"commit": {"committedDate": "2026-01-01T00:00:00Z"}}]}, "reviewThreads": {"nodes": []}});
        let pr = crate::prs::list::github::to_pr(&node, "me").unwrap();
        let (bucket, since) = bucket(&pr, "me").unwrap();
        assert_eq!(bucket, "updated");
        assert_eq!(since["replies"], 1);
        assert_eq!(since["commits"], 1);
        assert_eq!(since["pushed"], "2026-01-04T00:00:00Z");
        assert_eq!(since["lastWord"], "2026-01-02T00:00:00.000Z");
    }
}
