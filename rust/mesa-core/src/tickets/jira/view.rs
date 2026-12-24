//! A Jira view (tickets/providers.ts, Jira's `view` and `read`): checked against its site, turned into
//! JQL, and what it lists now.

use serde_json::{Map, Value, json};

use crate::cli::output::Failure;
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::{self, got};
use crate::tickets::views as ticket_views;

/// Jira's `view(input, check)`: the view on its site, checked against Jira when `check`.
pub(in crate::tickets) fn jira_view(
    s: &Sources,
    mut input: Map<String, Value>,
    check: bool,
) -> Got<Value> {
    let site_name = input.remove("site");
    let site = got!(jira::site_of(s, site_name.as_ref().and_then(Value::as_str)));
    if input.contains_key("board") && !input.contains_key("sprint") {
        input.insert("sprint".into(), json!("current"));
    }
    input.insert("provider".into(), json!("jira"));
    input.insert("site".into(), site["id"].clone());
    input.insert("siteName".into(), site["name"].clone());
    let raw = Value::Object(input);
    let mut view = match ticket_views::checked_view(&raw) {
        Ok(view) => view,
        Err(message) => return Some(Err(Failure::new("usage", message))),
    };
    if !check {
        return Some(Ok(view));
    }
    if let Some(board) = view["board"].as_f64() {
        got!(jira::sprints(s, &site, board, "active"));
        if let Some(found) = got!(jira::find_board(s, &site, board)) {
            view["boardName"] = found["name"].clone();
        }
    }
    if let Some(filter) = view["filter"].as_str().map(str::to_owned) {
        view["filterName"] = json!(got!(jira::filter_name(s, &site, &filter)));
    }
    Some(Ok(view))
}

/// `/\border\s+by\b/i`'s first match in `text`, by byte.
fn order_by(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let word = |i: usize| {
        b.get(i)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
    };
    (0..b.len()).find(|&i| {
        if (i > 0 && word(i - 1))
            || !b[i..]
                .get(..5)
                .is_some_and(|w| w.eq_ignore_ascii_case(b"order"))
        {
            return false;
        }
        let rest = &text[i + 5..];
        let gap = rest.len()
            - rest
                .trim_start_matches(crate::shared::formats::schema::is_js_space)
                .len();
        let after = i + 5 + gap;
        gap > 0
            && b[after..]
                .get(..2)
                .is_some_and(|w| w.eq_ignore_ascii_case(b"by"))
            && !word(after + 2)
    })
}

/// `viewJql`: `base` narrowed as the view says, in its order.
fn view_jql(view: &Value, base: &str) -> String {
    let at = order_by(base);
    let query = crate::shared::formats::schema::js_trim(at.map_or(base, |a| &base[..a]));
    let order = match at {
        Some(a) => &base[a..],
        None if view.get("board").is_some() => "ORDER BY Rank ASC",
        None => "ORDER BY updated DESC",
    };
    let mut clauses = Vec::new();
    if !query.is_empty() {
        clauses.push(format!("({query})"));
    }
    if view["everyone"] != true {
        clauses.push("assignee = currentUser()".into());
    }
    if view["showDone"] != true {
        clauses.push("statusCategory != Done".into());
    }
    format!(
        "{} {}",
        clauses.join(" AND "),
        crate::shared::formats::schema::js_trim(order)
    )
}

/// Jira's `read(view)`: what the view lists now, from page `at`. Every sprint of a ticket is read
/// for a page alone, as the id of the field that lists them takes a read of its own.
pub(in crate::tickets) fn jira_read(s: &Sources, view: &Value, at: Option<&str>) -> Got<Value> {
    let sites = got!(s.reached("atlassian"));
    let Some(site) = sites.iter().find(|x| x["id"] == view["site"]).cloned() else {
        let name = view
            .get("siteName")
            .unwrap_or(&view["site"])
            .as_str()
            .unwrap_or_default();
        let message = format!(
            "Atlassian is signed in to another site: reconnect to {name} to read this view"
        );
        return Some(Err(
            Failure::new("invalid_config", message).with(json!({"connect": "atlassian"}))
        ));
    };
    let (jql, sprints, note) = if let Some(board) = view["board"].as_f64() {
        let next = view["sprint"] == "next";
        let found = got!(jira::sprints(
            s,
            &site,
            board,
            if next { "future" } else { "active" }
        ));
        let picked: Vec<Value> = if next {
            found.into_iter().take(1).collect()
        } else {
            found
        };
        if picked.is_empty() {
            let name = view.get("boardName").map_or_else(
                || crate::shared::formats::js_json::number(board).to_string(),
                |n| n.as_str().unwrap_or_default().to_owned(),
            );
            let which = if next { "next" } else { "active" };
            (
                None,
                None,
                Some(format!("No {which} sprint on board {name}")),
            )
        } else {
            let ids: Vec<String> = picked
                .iter()
                .map(|p| {
                    crate::shared::formats::js_json::number(p["id"].as_f64().unwrap_or_default())
                        .to_string()
                })
                .collect();
            let base = if ids.len() == 1 {
                format!("sprint = {}", ids[0])
            } else {
                format!("sprint in ({})", ids.join(", "))
            };
            let names: Vec<Value> = picked.iter().map(|p| p["name"].clone()).collect();
            (Some(view_jql(view, &base)), Some(names), None)
        }
    } else {
        let base = match view["filter"].as_str().filter(|f| !f.is_empty()) {
            Some(f) => format!("filter = {f}"),
            None => view["jql"].as_str().unwrap_or_default().to_owned(),
        };
        (Some(view_jql(view, &base)), None, None)
    };
    let (found, next) = match &jql {
        Some(q) => {
            let field = match at {
                Some(_) => got!(jira::sprint_field(s, &site)),
                None => None,
            };
            got!(jira::search(s, &site, q, field.as_deref(), at))
        }
        None => (Vec::new(), None),
    };
    let tickets: Vec<Value> = found
        .into_iter()
        .map(|mut t| {
            let known = ["indeterminate", "new", "done"]
                .contains(&t["category"].as_str().unwrap_or_default());
            if !known {
                t["category"] = json!("new");
            }
            t["site"] = site["id"].clone();
            t
        })
        .collect();
    let mut out = json!({"tickets": tickets});
    if let Some(q) = jql {
        out["query"] = json!(q);
    }
    if let Some(s) = sprints {
        out["sprints"] = json!(s);
    }
    if let Some(n) = note {
        out["note"] = json!(n);
    }
    out["more"] = json!(next.is_some());
    out["next"] = json!(next);
    Some(Ok(out))
}
