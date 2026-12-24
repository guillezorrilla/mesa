//! A GitHub repo's open pull requests for `mesa prs` (prs/github.ts `readGithub` over
//! github-graphql.ts `ghGraphql` and github-pr.ts `toPr`, checked as its zod schema checks
//! them), and each one's Review bucket for me (prs/buckets.ts `bucketOf`).

use serde_json::{Value, json};

/// github.ts's QUERY with github-pr.ts's PR_FACTS, as core sends them.
pub const QUERY: &str = "query($owner: String!, $name: String!) {
  viewer { login }
  repository(owner: $owner, name: $name) {
    pullRequests(states: OPEN, first: 50, orderBy: {field: UPDATED_AT, direction: DESC}) {
      nodes { ...PrFacts }
    }
  }
}
fragment PrFacts on PullRequest {
  number title url headRefName updatedAt state
  author { login }
  reviewRequests(first: 20) { nodes { requestedReviewer { ... on User { login } } } }
  reviews(last: 50) { nodes { author { login } state submittedAt } }
  comments(last: 50) { nodes { author { login } createdAt } }
  commits(last: 50) { nodes { commit { committedDate } } }
  reviewThreads(first: 100) {
    nodes { isResolved comments(last: 50) { nodes { author { login } createdAt state } } }
  }
}";

/// One PR as `toPr` gives it: the head a row names, and the facts the bucket rule reads.
pub struct Pr {
    pub number: Value,
    pub title: String,
    pub url: String,
    pub branch: String,
    pub updated_at: String,
    /// The author's id (a GitHub login, an Atlassian account id) and name as people read it.
    pub author: String,
    pub author_name: String,
    pub state: &'static str,
    pub requested: bool,
    /// Author, `approved` | `changes` | `commented`, time.
    pub reviews: Vec<(String, &'static str, String)>,
    pub comments: Vec<(String, String)>,
    pub commits: Vec<String>,
    /// Who opened each thread, and whether it is resolved.
    pub threads: Vec<(String, bool)>,
}

/// Who I am and the PRs, or why the read failed and what the CLI said.
pub type Read = Result<(String, Vec<Pr>), Failure>;

/// `readGithub`: who I am and the repo's PRs, or the failed read's `reason` and `detail`;
/// `None` for a gh that does not answer in time or writes what is not UTF-8.
pub fn read(repo: &str) -> Option<Read> {
    let (owner, name) = repo.split_once('/').unwrap_or((repo, ""));
    let name = name.split('/').next().unwrap_or_default();
    let (query, owner, name) = (
        format!("query={QUERY}"),
        format!("owner={owner}"),
        format!("name={name}"),
    );
    let args = ["api", "graphql", "-f", &query, "-f", &owner, "-f", &name];
    let raw = match read_json("gh", &args, 30)? {
        Ok(raw) => raw,
        Err(failure) => return Some(Err(failure)),
    };
    Some(response(&raw).ok_or(("invalid-data", None)))
}

/// `runJson`'s read of one CLI: its stdout as JSON, else `failed` with what it said (execFile's
/// message when it said nothing) or `invalid-data`. shortcut: `None` past the timeout (core's
/// `timeout` problem) or for output that is not UTF-8, for the original.
pub fn read_json(cli: &str, args: &[&str], seconds: u64) -> Option<Result<Value, Failure>> {
    Some(read_text(cli, args, seconds)?.and_then(
        |said| match crate::shared::formats::js_json::parse(&said) {
            Some(Some(raw)) => Ok(raw),
            _ => Err(("invalid-data", None)),
        },
    ))
}

/// One CLI's stdout as it is, else `failed` with what it said; `None` as for `read_json`.
pub fn read_text(cli: &str, args: &[&str], seconds: u64) -> Option<Result<String, Failure>> {
    let ran = crate::shared::process::run(cli, args, seconds)?;
    Some(if ran.ok {
        Ok(ran.stdout)
    } else {
        Err(("failed", ran.detail().map(str::to_owned)))
    })
}

/// Why a read failed (`failed`, `invalid-data`) and what the CLI said.
pub type Failure = (&'static str, Option<String>);

/// Response's schema: the viewer's login and the PR nodes.
fn response(raw: &Value) -> Option<(String, Vec<Pr>)> {
    let data = raw.get("data")?;
    let me = data.get("viewer")?.get("login")?.as_str()?.to_owned();
    let nodes = nodes(data.get("repository")?.get("pullRequests")?)?;
    let prs = nodes
        .iter()
        .map(|n| to_pr(n, &me))
        .collect::<Option<Vec<_>>>()?;
    Some((me, prs))
}

/// `Nodes(...)`: `{nodes: [...]}`.
pub(super) fn nodes(v: &Value) -> Option<&Vec<Value>> {
    v.as_object()?.get("nodes")?.as_array()
}

pub(super) fn text(v: &Value, key: &str) -> Option<String> {
    Some(v.as_object()?.get(key)?.as_str()?.to_owned())
}

/// `Login`: a deleted account's null author is `ghost`.
pub(super) fn login(v: &Value, key: &str) -> Option<String> {
    match v.as_object()?.get(key)? {
        Value::Null => Some("ghost".into()),
        a => text(a, "login"),
    }
}

/// A nullable integer.
pub(super) fn line_of(v: &Value) -> Option<Value> {
    match v {
        Value::Null => Some(Value::Null),
        Value::Number(n) if n.as_f64()?.fract() == 0.0 => Some(v.clone()),
        _ => None,
    }
}

/// `HttpsUrl`: a URL on https, one plain link (no space, control or format character).
/// shortcut: z.url()'s parse is read as a host after `https://`; port WHATWG's parser if a
/// provider ever sends a URL this misjudges.
pub fn https_url(s: &str) -> bool {
    let plain = !s.chars().any(|c| {
        crate::shared::formats::schema::is_js_space(c)
            || c.is_control()
            || matches!(c, '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}')
    });
    let rest = s
        .get(..8)
        .filter(|p| p.eq_ignore_ascii_case("https://"))
        .map(|_| &s[8..]);
    plain && rest.is_some_and(|r| r.chars().next().is_some_and(|c| !"/?#".contains(c)))
}

/// `PrNode` checked, then `toPr`.
pub fn to_pr(n: &Value, me: &str) -> Option<Pr> {
    let number = n.get("number")?;
    if number.as_f64()?.fract() != 0.0 {
        return None;
    }
    let url = text(n, "url")?;
    if !https_url(&url) {
        return None;
    }
    let state = match text(n, "state")?.as_str() {
        "OPEN" => "open",
        "MERGED" => "merged",
        "CLOSED" => "closed",
        _ => return None,
    };
    let mut requested = false;
    for r in nodes(n.get("reviewRequests")?)? {
        match r.as_object()?.get("requestedReviewer")? {
            Value::Null => {}
            Value::Object(who) => match who.get("login") {
                None => {}
                Some(Value::String(l)) => requested |= l == me,
                Some(_) => return None,
            },
            _ => return None,
        }
    }
    let mut reviews = Vec::new();
    for r in nodes(n.get("reviews")?)? {
        let (author, word) = (login(r, "author")?, text(r, "state")?);
        let at = match r.as_object()?.get("submittedAt")? {
            Value::Null => None,
            v => Some(v.as_str()?.to_owned()),
        };
        if let Some(at) = at.filter(|a| !a.is_empty())
            && word != "PENDING"
            && word != "DISMISSED"
        {
            let state = match word.as_str() {
                "APPROVED" => "approved",
                "CHANGES_REQUESTED" => "changes",
                _ => "commented",
            };
            reviews.push((author, state, at));
        }
    }
    let mut comments = Vec::new();
    for c in nodes(n.get("comments")?)? {
        comments.push((login(c, "author")?, text(c, "createdAt")?));
    }
    let mut commits = Vec::new();
    for c in nodes(n.get("commits")?)? {
        commits.push(text(c.as_object()?.get("commit")?, "committedDate")?);
    }
    let mut threads = Vec::new();
    for t in nodes(n.get("reviewThreads")?)? {
        let resolved = t.as_object()?.get("isResolved")?.as_bool()?;
        let mut said = Vec::new();
        for c in nodes(t.as_object()?.get("comments")?)? {
            let (author, at, state) = (
                login(c, "author")?,
                text(c, "createdAt")?,
                text(c, "state")?,
            );
            // `submitted`: my pending drafts are not events yet.
            if state != "PENDING" {
                said.push((author, at));
            }
        }
        if let Some((first, _)) = said.first() {
            threads.push((first.clone(), resolved));
            comments.extend(std::mem::take(&mut said));
        }
    }
    // Conversation comments first, then each thread's, as toPr spreads them.
    Some(Pr {
        number: number.clone(),
        title: text(n, "title")?,
        url,
        branch: text(n, "headRefName")?,
        updated_at: text(n, "updatedAt")?,
        author_name: login(n, "author")?,
        author: login(n, "author")?,
        state,
        requested,
        reviews,
        comments,
        commits,
        threads,
    })
}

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
    let mine_said = pr.reviews.iter().filter(|r| r.0 == me).map(|r| &r.2);
    let mine_said = mine_said.chain(pr.comments.iter().filter(|c| c.0 == me).map(|c| &c.1));
    // `latest`: none is -Infinity, before every time.
    let last = mine_said.filter_map(|t| ms(t)).max();
    let after = |t: &str| ms(t).is_some_and(|m| last.is_none_or(|l| m > l));
    let commits = pr.commits.iter().filter(|c| after(c)).count();
    let replies = pr
        .comments
        .iter()
        .filter(|(who, at)| who == &pr.author && after(at))
        .count();
    let mine: Vec<_> = pr.threads.iter().filter(|t| t.0 == me).collect();
    let since = json!({
        "lastWord": last.map(crate::shared::state::iso),
        "commits": commits,
        "replies": replies,
        "resolved": mine.iter().filter(|t| t.1).count(),
        "threads": mine.len(),
    });
    if pr.state != "open" {
        return Some(("done", since));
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
    fn urls_are_plain_https_links() {
        assert!(https_url("https://github.com/a/b/pull/1"));
        assert!(https_url("HTTPS://github.com/x"));
        assert!(!https_url("http://github.com/x"));
        assert!(!https_url("https:///x"));
        assert!(!https_url("https://github.com/a b"));
        assert!(!https_url("https://github.com/\u{200b}"));
    }

    #[test]
    fn buckets_follow_my_last_word() {
        let node = json!({"number": 1, "title": "t", "url": "https://x/1", "headRefName": "b", "updatedAt": "2026-01-01T00:00:00Z", "state": "OPEN", "author": {"login": "a"},
            "reviewRequests": {"nodes": []}, "reviews": {"nodes": [{"author": {"login": "me"}, "state": "APPROVED", "submittedAt": "2026-01-02T00:00:00Z"}]},
            "comments": {"nodes": [{"author": {"login": "a"}, "createdAt": "2026-01-03T00:00:00Z"}]}, "commits": {"nodes": []}, "reviewThreads": {"nodes": []}});
        let pr = to_pr(&node, "me").unwrap();
        let (bucket, since) = bucket(&pr, "me").unwrap();
        assert_eq!(bucket, "updated");
        assert_eq!(since["replies"], 1);
        assert_eq!(since["lastWord"], "2026-01-02T00:00:00.000Z");
    }
}
