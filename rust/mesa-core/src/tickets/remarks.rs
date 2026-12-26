//! What people did on a ticket that can ask a bot (bots/asks): its comments with their authors'
//! accounts, and who put each of its `bot:` labels on it, as each provider tells it.

use serde_json::{Value, json};

use crate::sources::calls::{linear, nullish, text_of};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::{self, got};
use crate::tickets::{clickup, github};

/// An account on a ticket provider or a forge.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    /// Whether it is the account the person is signed in with.
    pub mine: bool,
    /// As people read it: anyone can take another's, so it decides nothing.
    pub name: String,
    /// What names this account alone, the one a person would type first.
    pub handles: Vec<String>,
}

/// A comment on a ticket or a pull request.
#[derive(Clone, Debug)]
pub struct Comment {
    pub id: String,
    /// When it was written, in ms.
    pub at: i64,
    pub url: String,
    pub text: String,
    pub by: Person,
}

/// A label of a ticket, and who put it there last and when, where the provider tells.
#[derive(Clone, Debug)]
pub struct Label {
    pub name: String,
    pub at: Option<i64>,
    pub by: Option<Person>,
}

#[derive(Clone, Debug, Default)]
pub struct Remarks {
    pub comments: Vec<Comment>,
    pub labels: Vec<Label>,
}

/// The labels of a ticket row that name a bot start with this.
pub const BOT_LABEL: &str = "bot:";

/// A provider's time, in ms: Jira writes its offset with no colon, ClickUp ms as text.
pub(crate) fn ms(at: &Value) -> Option<i64> {
    let text = at.as_str()?;
    if let Ok(ms) = text.parse::<i64>() {
        return Some(ms);
    }
    if let Some(ms) = crate::shared::formats::schema::iso_offset_ms(text) {
        return Some(ms);
    }
    let cut = text.len().checked_sub(2)?;
    let (head, minutes) = (text.get(..cut)?, text.get(cut..)?);
    crate::shared::formats::schema::iso_offset_ms(&format!("{head}:{minutes}"))
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// The account `id` called `name`, known by `handles` too, beside the signed-in one's id `me`.
pub(crate) fn person(me: &str, id: &str, name: &Value, handles: &[&Value]) -> Person {
    let mut known: Vec<String> = handles.iter().map(|h| s(h).to_owned()).collect();
    known.push(id.to_owned());
    known.retain(|h| !h.is_empty());
    let name = name.as_str().filter(|n| !n.is_empty()).unwrap_or("Someone");
    Person {
        mine: !me.is_empty() && me == id,
        name: crate::shared::text::untrusted::short(name, 80).unwrap_or_default(),
        handles: known,
    }
}

/// The `bot:` labels of the ticket row `ticket`.
pub(crate) fn bot_labels(ticket: &Value) -> Vec<&str> {
    let labels = ticket["activity"]["labels"]
        .as_array()
        .into_iter()
        .flatten();
    labels
        .filter_map(Value::as_str)
        .filter(|l| l.to_lowercase().starts_with(BOT_LABEL))
        .collect()
}

/// The comments on `ticket`, a row of `view`, written after `since` (more where the provider cannot
/// say), and its `bot:` labels. `me` is the id of the signed-in account.
pub fn read(src: &Sources, view: &Value, ticket: &Value, me: &str, since: i64) -> Got<Remarks> {
    match view["provider"].as_str() {
        Some("jira") | None => of_jira(src, ticket, me),
        Some("github") => of_github(src, ticket, me, since),
        Some("linear") => of_linear(src, ticket, me),
        Some("clickup") => of_clickup(src, view, ticket, me),
        _ => None,
    }
}

/// Each `bot:` label of `ticket` with who `added` says put it there.
fn labels(ticket: &Value, added: impl Fn(&str) -> (Option<i64>, Option<Person>)) -> Vec<Label> {
    let of = |name: &str| {
        let (at, by) = added(name);
        let name = name.to_lowercase();
        Label { name, at, by }
    };
    bot_labels(ticket).into_iter().map(of).collect()
}

/// shortcut: Jira and Linear are asked for a ticket's newest 50 comments; page them if a ticket ever
/// gets more between two ticks.
fn of_jira(src: &Sources, ticket: &Value, me: &str) -> Got<Remarks> {
    let key = s(&ticket["key"]);
    let what = format!("Jira issue {key}");
    let base = format!("{}/issue/{key}", jira::jira_api(s(&ticket["site"])));
    let by = |p: &Value| {
        let id = p["accountId"].as_str()?;
        Some(person(me, id, &p["displayName"], &[&p["emailAddress"]]))
    };
    let url = format!("{base}/comment?expand=renderedBody&orderBy=-created&maxResults=50");
    let page = got!(jira::read_item(
        src,
        &url,
        &format!("{what}'s comments"),
        |b| b["comments"].is_array()
    ));
    let mut comments = Vec::new();
    for c in page["comments"].as_array()? {
        // A comment with no account behind it asks nothing.
        let (Some(by), Some(at)) = (by(&c["author"]), ms(&c["created"])) else {
            continue;
        };
        let id = s(&c["id"]);
        let url = format!("{}?focusedCommentId={id}", s(&ticket["url"]));
        comments.push(Comment {
            id: id.to_owned(),
            at,
            text: jira::markdown(&c["renderedBody"], &url),
            url,
            by,
        });
    }
    if bot_labels(ticket).is_empty() {
        return Some(Ok(Remarks {
            comments,
            labels: Vec::new(),
        }));
    }
    let url = format!("{base}?fields=creator,created&expand=changelog");
    let issue = got!(jira::read_item(src, &url, &what, |b| b["fields"].is_object()));
    let histories = issue["changelog"]["histories"].as_array();
    let has = |v: &Value, label: &str| s(v).split(' ').any(|l| l.eq_ignore_ascii_case(label));
    let added = |label: &str| {
        let adds = |h: &&Value| {
            let mut items = h["items"].as_array().into_iter().flatten();
            items.any(|i| {
                i["field"] == "labels"
                    && has(&i["toString"], label)
                    && !has(&i["fromString"], label)
            })
        };
        let newest = histories
            .into_iter()
            .flatten()
            .filter(adds)
            .max_by_key(|h| ms(&h["created"]));
        match newest {
            Some(h) => (ms(&h["created"]), by(&h["author"])),
            // It was made with the label, unless its history goes on past what was read.
            None if issue["changelog"]["total"].as_u64() <= histories.map(|h| h.len() as u64) => {
                let fields = &issue["fields"];
                (ms(&fields["created"]), by(&fields["creator"]))
            }
            None => (None, None),
        }
    };
    let labels = labels(ticket, added);
    Some(Ok(Remarks { comments, labels }))
}

fn of_github(src: &Sources, ticket: &Value, me: &str, since: i64) -> Got<Remarks> {
    let key = s(&ticket["key"]);
    let path = github::issue_path(key)?;
    let by = |u: &Value| {
        let login = u["login"].as_str()?;
        let mut by = person(me, &github::id_text(&u["id"]), &u["login"], &[]);
        // Its number is no handle: another account's login can be the same digits.
        by.handles = vec![login.to_owned()];
        Some(by)
    };
    let since = crate::shared::state::iso(since);
    let found = got!(github::pages(
        src,
        &format!("{path}/comments?since={since}"),
        &format!("GitHub issue {key}'s comments"),
        "",
        |c| c["id"].is_number() && text_of(c, "created_at") && nullish(c, "body")
    ));
    let comments = found.iter().filter_map(|c| {
        Some(Comment {
            id: github::id_text(&c["id"]),
            at: ms(&c["created_at"])?,
            url: c["html_url"]
                .as_str()
                .unwrap_or(s(&ticket["url"]))
                .to_owned(),
            text: s(&c["body"]).to_owned(),
            by: by(&c["user"])?,
        })
    });
    let comments = comments.collect();
    let events = if bot_labels(ticket).is_empty() {
        Vec::new()
    } else {
        got!(github::pages(
            src,
            &format!("{path}/events"),
            &format!("GitHub issue {key}'s events"),
            "",
            Value::is_object
        ))
    };
    let added = |label: &str| {
        let adds = |e: &&Value| {
            e["event"] == "labeled" && s(&e["label"]["name"]).eq_ignore_ascii_case(label)
        };
        match events.iter().rev().find(adds) {
            Some(e) => (ms(&e["created_at"]), by(&e["actor"])),
            None => (None, None),
        }
    };
    let labels = labels(ticket, added);
    Some(Ok(Remarks { comments, labels }))
}

/// Linear gives both newest first.
const LINEAR: &str = "query TicketRemarks($id: String!) { issue(id: $id) { createdAt creator { id name email } comments(first: 50) { nodes { id url body createdAt user { id name email } } } history(first: 50) { nodes { createdAt actor { id name email } addedLabels { name } } pageInfo { hasNextPage } } } }";

fn of_linear(src: &Sources, ticket: &Value, me: &str) -> Got<Remarks> {
    let key = s(&ticket["key"]);
    let by = |u: &Value| Some(person(me, u["id"].as_str()?, &u["name"], &[&u["email"]]));
    let what = format!("Linear issue {key}");
    let data = got!(linear(src, LINEAR, json!({"id": key}), &what, |d| {
        let i = &d["issue"];
        i["comments"]["nodes"].is_array() && i["history"]["nodes"].is_array()
    }));
    let issue = &data["issue"];
    let comments = issue["comments"]["nodes"].as_array()?.iter();
    let comments = comments.filter_map(|c| {
        Some(Comment {
            id: s(&c["id"]).to_owned(),
            at: ms(&c["createdAt"])?,
            url: c["url"].as_str().unwrap_or(s(&ticket["url"])).to_owned(),
            text: s(&c["body"]).to_owned(),
            by: by(&c["user"])?,
        })
    });
    let comments = comments.collect();
    let history = &issue["history"];
    let added = |label: &str| {
        let adds = |h: &&Value| {
            let mut names = h["addedLabels"].as_array().into_iter().flatten();
            names.any(|l| s(&l["name"]).eq_ignore_ascii_case(label))
        };
        let all = history["nodes"].as_array().into_iter().flatten();
        match all.filter(adds).max_by_key(|h| ms(&h["createdAt"])) {
            Some(h) => (ms(&h["createdAt"]), by(&h["actor"])),
            // It was made with the label, unless its history goes on past what was read.
            None if history["pageInfo"]["hasNextPage"] == false => {
                (ms(&issue["createdAt"]), by(&issue["creator"]))
            }
            None => (None, None),
        }
    };
    let labels = labels(ticket, added);
    Some(Ok(Remarks { comments, labels }))
}

/// ClickUp's API does not say who tagged a task, or when.
fn of_clickup(src: &Sources, view: &Value, ticket: &Value, me: &str) -> Got<Remarks> {
    let key = s(&ticket["key"]);
    // A custom id is found in its Workspace.
    let workspace = if key.contains('-') {
        s(&view["workspace"])
    } else {
        ""
    };
    let what = format!("ClickUp task {key}");
    let found = got!(clickup::comments(src, key, workspace, &what));
    let comments = found.iter().filter_map(|c| {
        let user = &c["user"];
        let id = crate::shared::formats::js_json::number_text(user["id"].as_f64()?);
        let comment = s(&c["id"]);
        Some(Comment {
            id: comment.to_owned(),
            at: ms(&c["date"])?,
            url: format!("{}?comment={comment}", s(&ticket["url"])),
            text: s(&c["comment_text"]).to_owned(),
            by: person(me, &id, &user["username"], &[&user["email"]]),
        })
    });
    Some(Ok(Remarks {
        comments: comments.collect(),
        labels: labels(ticket, |_| (None, None)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_each_providers_time() {
        let at = Some(1_767_344_400_000);
        for text in [
            "2026-01-02T09:00:00Z",
            "2026-01-02T09:00:00.000+0000",
            "2026-01-02T11:00:00.000000+02:00",
            "1767344400000",
        ] {
            assert_eq!(ms(&json!(text)), at, "{text}");
        }
        assert_eq!(ms(&json!("soon")), None);
    }

    #[test]
    fn an_account_is_the_persons_by_its_id_and_never_by_its_name() {
        let by = person("5", "7", &json!("Rowan"), &[&json!("rowan@example.com")]);
        assert!(!by.mine && by.handles == ["rowan@example.com", "7"]);
        assert!(person("7", "7", &Value::Null, &[]).mine);
        assert!(!person("", "", &Value::Null, &[]).mine);
    }
}
