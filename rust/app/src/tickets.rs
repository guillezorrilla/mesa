//! tickets/service.ts over the ticket providers (tickets/providers.ts): a project's tickets read
//! live through its tracker's followed views, a view checked and added or counted, and the Jira
//! reads a view or panel names (boards, filters, fields). Each provider's row is its own module
//! (jira.rs, github_tickets.rs, clickup.rs, linear.rs).

use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::jira::{self, got};
use crate::output::{Failure, say_data, usage_error};
use crate::source_fetch::{Got, Sources};
use crate::ticket_views::{self, describe};

/// A view query and its provider.
type Query = (&'static str, Map<String, Value>);

/// `viewOf`: the view query VIEW_FLAGS name, checked as the CLI checks it, and its provider.
fn view_query(call: &Call) -> Option<Result<Query, ExitCode>> {
    let json = call.json;
    let text = |name: &str| call.values.value(name);
    let given = text("provider").unwrap_or("jira");
    let wanted = crate::schema::js_trim(given).to_lowercase();
    let own: [(&str, &str, &[&str]); 4] = [
        (
            "jira",
            "Jira",
            &["board", "sprint", "filter", "jql", "site"],
        ),
        (
            "github",
            "GitHub Issues",
            &["repo", "project", "label", "milestone"],
        ),
        (
            "clickup",
            "ClickUp",
            &["list", "folder", "space", "view", "workspace"],
        ),
        (
            "linear",
            "Linear",
            &["team", "cycle", "linear-project", "view"],
        ),
    ];
    let Some(&(provider, _, mine)) = own.iter().find(|(id, _, _)| *id == wanted) else {
        let message = format!("no ticket provider {given}; one of jira, github, clickup, linear");
        return Some(Err(usage_error(json, &message)));
    };
    for (other, name, flags) in own {
        let named: Vec<String> = flags
            .iter()
            .filter(|f| other != provider && !mine.contains(f) && text(f).is_some())
            .map(|f| format!("--{f}"))
            .collect();
        if !named.is_empty() {
            let message = format!("{}: for {name} views only", named.join(", "));
            return Some(Err(usage_error(json, &message)));
        }
    }
    let mut query = Map::new();
    let filled = |k: &str| text(k).filter(|v| !v.is_empty());
    match provider {
        "jira" => {
            if let Some(board) = text("board") {
                let t = crate::schema::js_trim(board);
                // Number() reads 0x, 0o and 0b too: the original's.
                if t.len() > 1 && t.as_bytes()[0] == b'0' && t.as_bytes()[1].is_ascii_alphabetic() {
                    return None;
                }
                let n: f64 = if t.is_empty() {
                    0.0
                } else {
                    t.parse().unwrap_or(f64::NAN)
                };
                if !(n.is_finite() && n.fract() == 0.0 && n > 0.0) {
                    return Some(Err(usage_error(
                        json,
                        "--board takes a board id; see mesa tickets boards",
                    )));
                }
                query.insert("board".into(), crate::js_json::number(n));
            }
            if let Some(sprint) = text("sprint") {
                if sprint != "current" && sprint != "next" {
                    return Some(Err(usage_error(json, "--sprint is current or next")));
                }
                query.insert("sprint".into(), json!(sprint));
            }
            for key in ["filter", "jql"] {
                if let Some(v) = text(key) {
                    query.insert(key.into(), json!(v));
                }
            }
        }
        "github" => {
            query.insert("provider".into(), json!("github"));
            for key in ["repo", "project"] {
                if let Some(v) = filled(key) {
                    query.insert(key.into(), json!(v));
                }
            }
            if let Some(label) = text("label") {
                let labels: Vec<&str> = label
                    .split(',')
                    .map(crate::schema::js_trim)
                    .filter(|l| !l.is_empty())
                    .collect();
                if !labels.is_empty() {
                    query.insert("labels".into(), json!(labels));
                }
            }
            if let Some(v) = filled("milestone") {
                query.insert("milestone".into(), json!(v));
            }
        }
        "linear" => {
            if let Some(cycle) = text("cycle")
                && cycle != "current"
                && cycle != "next"
            {
                return Some(Err(usage_error(json, "--cycle is current or next")));
            }
            query.insert("provider".into(), json!("linear"));
            for (flag, key) in [
                ("team", "team"),
                ("cycle", "cycle"),
                ("linear-project", "project"),
                ("view", "view"),
            ] {
                if let Some(v) = filled(flag) {
                    query.insert(key.into(), json!(v));
                }
            }
        }
        "clickup" => {
            query.insert("provider".into(), json!("clickup"));
            for key in ["list", "folder", "space", "view", "workspace"] {
                if let Some(v) = filled(key) {
                    query.insert(key.into(), json!(v));
                }
            }
        }
        _ => return None,
    }
    if call.values.given("everyone") {
        query.insert("everyone".into(), json!(true));
    }
    if call.values.given("show-done") {
        query.insert("showDone".into(), json!(true));
    }
    if provider == "jira"
        && let Some(site) = filled("site")
    {
        query.insert("site".into(), json!(site));
    }
    Some(Ok((provider, query)))
}

/// The first issue JiraViewSchema finds in `view`, in its order.
fn jira_issue(view: &Value) -> Option<&'static str> {
    let units = |k: &str| {
        view[k]
            .as_str()
            .map(|s| crate::schema::js_trim(s).encode_utf16().count())
    };
    if let Some(message) = ticket_views::name_issue(view) {
        return Some(message);
    }
    if view["filter"]
        .as_str()
        .is_some_and(|f| f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()))
    {
        return Some("Invalid string: must match pattern /^\\d+$/");
    }
    match units("jql") {
        Some(0) => return Some("Too small: expected string to have >=1 characters"),
        Some(2001..) => return Some("Too big: expected string to have <=2000 characters"),
        _ => {}
    }
    let count = ["board", "filter", "jql"]
        .iter()
        .filter(|k| view.get(**k).is_some())
        .count();
    if count != 1 {
        return Some("a view names exactly one of a board, a saved filter, or JQL");
    }
    if view.get("sprint").is_some() && view.get("board").is_none() {
        return Some("only a board view has a sprint");
    }
    None
}

/// Jira's `view(input, check)`: the view on its site, checked against Jira when `check`.
fn jira_view(s: &Sources, mut input: Map<String, Value>, check: bool) -> Got<Value> {
    let site_name = input.remove("site");
    let site = got!(jira::site_of(s, site_name.as_ref().and_then(Value::as_str)));
    if input.contains_key("board") && !input.contains_key("sprint") {
        input.insert("sprint".into(), json!("current"));
    }
    input.insert("provider".into(), json!("jira"));
    input.insert("site".into(), site["id"].clone());
    input.insert("siteName".into(), site["name"].clone());
    let raw = Value::Object(input);
    let Some(mut view) = ticket_views::parse_view(&raw) else {
        let message = jira_issue(&raw)?;
        return Some(Err(Failure::new("usage", message)));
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
        let gap = rest.len() - rest.trim_start_matches(crate::schema::is_js_space).len();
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
    let query = crate::schema::js_trim(at.map_or(base, |a| &base[..a]));
    let order = match at {
        Some(a) => &base[a..],
        None if view.get("board").is_some() => "ORDER BY Rank ASC",
        None => "ORDER BY updated DESC",
    };
    let mut clauses = vec![format!("({query})")];
    if view["everyone"] != true {
        clauses.push("assignee = currentUser()".into());
    }
    if view["showDone"] != true {
        clauses.push("statusCategory != Done".into());
    }
    format!(
        "{} {}",
        clauses.join(" AND "),
        crate::schema::js_trim(order)
    )
}

/// Jira's `read(view)`: what the view lists now.
fn jira_read(s: &Sources, view: &Value) -> Got<Value> {
    let sites = got!(jira::connected(s));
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
                || crate::js_json::number(board).to_string(),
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
                .map(|p| crate::js_json::number(p["id"].as_f64().unwrap_or_default()).to_string())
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
    let found = match &jql {
        Some(q) => got!(jira::search(s, &site, q)),
        None => Vec::new(),
    };
    let more = found.len() >= jira::TICKETS;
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
    out["more"] = json!(more);
    Some(Ok(out))
}

/// `liveSessions`: the live sessions started from each ticket, by its provider and item id.
pub(crate) fn live_sessions(call: &Call) -> Option<Vec<(String, Value)>> {
    let dir = crate::profile::path(call, "sessions")?;
    let mut out = Vec::new();
    for record in crate::records::readable(std::path::Path::new(&dir))? {
        let from = &record.get("from").cloned().unwrap_or(Value::Null);
        let provider = from["source"].as_str().unwrap_or_default();
        if !["jira", "github", "clickup", "linear"].contains(&provider) || !from.is_object() {
            continue;
        }
        if record.get("endedAt").is_some_and(|e| !e.is_null()) {
            continue;
        }
        let id = format!("{provider}:{}", from["id"].as_str()?);
        out.push((
            id,
            json!({"id": record.get("id")?, "project": record.get("project")?}),
        ));
    }
    Some(out)
}

/// The source a provider's connection is.
fn source_of(provider: &str) -> &'static str {
    match provider {
        "jira" => "atlassian",
        "github" => "github",
        "clickup" => "clickup",
        _ => "linear",
    }
}

/// The row's `view`; `Ok(Err(code))` when the input answers itself (a project not found).
fn provider_view(
    call: &Call,
    s: &Sources,
    provider: &str,
    input: Map<String, Value>,
    check: bool,
) -> Got<Result<Value, ExitCode>> {
    let view = match provider {
        "jira" => return Some(jira_view(s, input, check)?.map(Ok)),
        "github" => match crate::github_tickets::view(call, s, input, check)? {
            Ok(Ok(v)) => v,
            other => return Some(other),
        },
        "linear" => match crate::linear::view(s, input)? {
            Ok(v) => v,
            Err(f) => return Some(Err(f)),
        },
        "clickup" => match crate::clickup::view(s, &input, check)? {
            Ok(v) => v,
            Err(f) => return Some(Err(f)),
        },
        _ => return None,
    };
    match ticket_views::parse_view(&view) {
        Some(parsed) => Some(Ok(Ok(parsed))),
        None => Some(Err(Failure::new("usage", ticket_views::name_issue(&view)?))),
    }
}

/// The row's `read`.
fn provider_read(s: &Sources, view: &Value) -> Got<Value> {
    match view["provider"].as_str() {
        Some("jira") | None => jira_read(s, view),
        Some("github") => crate::github_tickets::read(s, view),
        Some("linear") => crate::linear::read(s, view),
        Some("clickup") => crate::clickup::read(s, view),
        _ => None,
    }
}

/// The row's `me`.
fn provider_me(s: &Sources, provider: &str) -> Got<Value> {
    match provider {
        "jira" => jira::me(s),
        "github" => crate::github_tickets::me(s),
        "linear" => crate::linear::me(s),
        "clickup" => crate::clickup::me(s),
        _ => None,
    }
}

/// `$e`'s value, or the command answering with its failure.
macro_rules! or_fail {
    ($json:expr, $e:expr) => {
        match $e? {
            Ok(v) => v,
            Err(f) => return Some(Failure::answer(&f, $json)),
        }
    };
}

/// `$e`'s value, or its own answer (a config that does not open).
macro_rules! or_code {
    ($e:expr) => {
        match $e? {
            Ok(v) => v,
            Err(code) => return Some(code),
        }
    };
}
pub(crate) use {or_code, or_fail};

/// `text.slice(0, n)` in UTF-16 units; `None` when it would cut a character in two.
fn utf16_head(text: &str, n: usize) -> Option<&str> {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        if units == n {
            return Some(&text[..at]);
        }
        units += c.len_utf16();
        if units > n {
            return None;
        }
    }
    Some(text)
}

fn lines_or(lines: Vec<String>, none: &str) -> String {
    if lines.is_empty() {
        none.to_owned()
    } else {
        lines.join("\n")
    }
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// The tickets commands that read a provider.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let src = Sources::of(call)?;
    let site_flag = call.values.value("site");
    let search = call.values.value("search");
    match call.name.as_str() {
        "tickets boards" => {
            let site = or_fail!(json, jira::site_of(&src, site_flag));
            let boards = or_fail!(json, jira::boards(&src, &site, search));
            let lines = boards.iter().map(|b| {
                let project = b["project"]
                    .as_str()
                    .map(|p| format!(", {p}"))
                    .unwrap_or_default();
                format!(
                    "{}  {} ({}{project})",
                    b["id"],
                    s(&b["name"]),
                    s(&b["type"])
                )
            });
            let data = json!({"site": {"id": site["id"], "name": site["name"]}, "boards": boards});
            Some(say_data(
                json,
                &data,
                &lines_or(lines.collect(), "No boards."),
            ))
        }
        "tickets filters" => {
            let site = or_fail!(json, jira::site_of(&src, site_flag));
            let filters = or_fail!(json, jira::filters(&src, &site, search));
            let lines = filters
                .iter()
                .map(|f| format!("{}  {}", s(&f["id"]), s(&f["name"])));
            let data =
                json!({"site": {"id": site["id"], "name": site["name"]}, "filters": filters});
            Some(say_data(
                json,
                &data,
                &lines_or(lines.collect(), "No saved filters."),
            ))
        }
        "tickets fields" => {
            let site = or_fail!(json, jira::site_of(&src, site_flag));
            let fields = or_fail!(json, jira::fields(&src, &site, search));
            let shown = or_code!(ticket_views::read(call))["fields"].clone();
            let ids: Vec<&Value> = shown.as_array()?.iter().map(|f| &f["id"]).collect();
            let lines = fields.iter().map(|f| {
                let star = if ids.contains(&&f["id"]) { "*" } else { " " };
                format!("{star} {}  {}", s(&f["id"]), s(&f["name"]))
            });
            let text = lines_or(lines.collect(), "No fields.");
            let data = json!({"site": {"id": site["id"], "name": site["name"]}, "fields": fields, "shown": shown});
            Some(say_data(json, &data, &text))
        }
        // setFields: a field not shown yet needs the site's list.
        "tickets fields set" => {
            let shown = or_code!(ticket_views::read(call))["fields"].clone();
            let ids = call.rest("ids");
            let known = if ids.iter().all(|id| {
                shown
                    .as_array()
                    .is_some_and(|f| f.iter().any(|x| x["id"] == id.as_str()))
            }) {
                shown.as_array()?.clone()
            } else {
                let site = or_fail!(json, jira::site_of(&src, site_flag));
                or_fail!(json, jira::fields(&src, &site, None))
            };
            let mut chosen: Vec<Value> = Vec::new();
            for id in ids {
                if chosen.iter().any(|f| f["id"] == id.as_str()) {
                    continue;
                }
                let Some(found) = known.iter().find(|f| f["id"] == id.as_str()) else {
                    return Some(usage_error(
                        json,
                        &format!("no Jira field {id}; see mesa tickets fields"),
                    ));
                };
                chosen.push(found.clone());
            }
            ticket_views::set_fields(call, chosen)
        }
        "tickets preview" | "tickets views add" => {
            let (provider, mut query) = match view_query(call)? {
                Ok(q) => q,
                Err(code) => return Some(code),
            };
            let adding = call.name == "tickets views add";
            if adding {
                let mut named = Map::new();
                named.insert("name".into(), json!(call.one("name")?));
                named.extend(query);
                query = named;
            } else {
                query.insert("name".into(), json!("preview"));
            }
            let view = or_code!(Some(or_fail!(
                json,
                provider_view(call, &src, provider, query, adding)
            )));
            if adding {
                return ticket_views::add(call, &view);
            }
            let read = or_fail!(json, provider_read(&src, &view));
            let count = read["tickets"].as_array()?.len();
            let more = read.get("more").cloned().unwrap_or(json!(false));
            let mut data = json!({"describe": describe(&view)?, "jql": read.get("query").cloned().unwrap_or(Value::Null), "count": count, "more": more});
            for k in ["sprints", "note"] {
                if let Some(v) = read.get(k) {
                    data[k] = v.clone();
                }
            }
            let more = if read["more"] == true { " or more" } else { "" };
            let text = data["note"].as_str().map_or_else(
                || format!("{count}{more} tickets: {}", s(&data["describe"])),
                str::to_owned,
            );
            Some(say_data(json, &data, &text))
        }
        "tickets" => list(call, &src),
        "tickets locations" => {
            let data = or_fail!(json, crate::clickup::locations(&src));
            let mut lines = Vec::new();
            for w in data["workspaces"].as_array()? {
                lines.push(format!("{} ({})", s(&w["name"]), s(&w["id"])));
                for sp in w["spaces"].as_array()? {
                    lines.push(format!("  Space {} ({})", s(&sp["name"]), s(&sp["id"])));
                    for f in sp["folders"].as_array()? {
                        lines.push(format!("    Folder {} ({})", s(&f["name"]), s(&f["id"])));
                        for l in f["lists"].as_array()? {
                            lines.push(format!("      List {} ({})", s(&l["name"]), s(&l["id"])));
                        }
                    }
                    for l in sp["lists"].as_array()? {
                        lines.push(format!("    List {} ({})", s(&l["name"]), s(&l["id"])));
                    }
                }
            }
            Some(say_data(
                json,
                &data,
                &lines_or(lines, "No ClickUp Workspaces."),
            ))
        }
        "tickets saved-views" => {
            let data = or_fail!(json, crate::clickup::saved_views(&src));
            let lines = data["views"].as_array()?.iter().map(|v| {
                let (name, kind, at, id) = (&v["name"], &v["type"], &v["where"], &v["id"]);
                format!("{}: {} in {} ({})", s(name), s(kind), s(at), s(id))
            });
            Some(say_data(
                json,
                &data,
                &lines_or(lines.collect(), "No saved ClickUp views."),
            ))
        }
        "tickets teams" => {
            let teams = or_fail!(json, crate::linear::teams(&src));
            let lines = teams
                .iter()
                .map(|t| format!("{}  {}", s(&t["key"]), s(&t["name"])));
            let text = lines_or(lines.collect(), "No Linear teams.");
            Some(say_data(json, &json!(teams), &text))
        }
        "tickets team" => {
            let data = or_fail!(json, crate::linear::team_info(&src, call.one("team")?));
            let cycle = |c: &Value| -> Option<String> {
                if !c.is_object() {
                    return Some("none".into());
                }
                Some(format!(
                    "{}, {} to {}",
                    s(&c["name"]),
                    utf16_head(s(&c["startsAt"]), 10)?,
                    utf16_head(s(&c["endsAt"]), 10)?
                ))
            };
            let named = |k: &str| {
                let list: Vec<String> = data[k]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|x| format!("{} ({})", s(&x["name"]), s(&x["id"])))
                    .collect();
                if list.is_empty() {
                    "none".to_owned()
                } else {
                    list.join(", ")
                }
            };
            let text = [
                format!("Current cycle: {}", cycle(&data["cycles"]["current"])?),
                format!("Next cycle: {}", cycle(&data["cycles"]["next"])?),
                format!("Projects: {}", named("projects")),
                format!("Custom views: {}", named("views")),
            ]
            .join("\n");
            Some(say_data(json, &data, &text))
        }
        "tickets repos" => {
            let origin = match call.values.value("project") {
                Some(p) => or_code!(crate::github_tickets::origin(call, p)),
                None => None,
            };
            let data = or_fail!(json, crate::github_tickets::repos(&src, origin.as_deref()));
            let mut lines: Vec<String> = data["repos"]
                .as_array()?
                .iter()
                .map(|r| {
                    let mark = if r["origin"] == true {
                        "  (this project's remote)"
                    } else {
                        ""
                    };
                    format!("{}{mark}", s(&r["fullName"]))
                })
                .collect();
            if lines.is_empty() {
                lines.push("Mesa can read no repos yet.".into());
            }
            lines.push(format!("More: {}", s(&data["install"])));
            Some(say_data(json, &data, &lines.join("\n")))
        }
        "tickets repo" => {
            let data = or_fail!(json, crate::github_tickets::repo(&src, call.one("repo")?));
            let labels: Vec<&str> = data["labels"]
                .as_array()?
                .iter()
                .map(|l| s(&l["name"]))
                .collect();
            let miles: Vec<String> = data["milestones"]
                .as_array()?
                .iter()
                .map(|m| format!("{} ({})", s(&m["title"]), m["number"]))
                .collect();
            let or_none = |t: String| if t.is_empty() { "none".to_owned() } else { t };
            let text = format!(
                "Labels: {}\nMilestones: {}",
                or_none(labels.join(", ")),
                or_none(miles.join(", "))
            );
            Some(say_data(json, &data, &text))
        }
        _ => None,
    }
}

/// `tickets.list` for a tracker with views to read: each read now, a ticket in two listed once.
fn list(call: &Call, src: &Sources) -> Option<ExitCode> {
    let json = call.json;
    let key = call.one("project")?;
    if let Err(code) = crate::projects::opened(call, key)? {
        return Some(code);
    }
    let file = or_code!(ticket_views::read(call));
    let tracker = ticket_views::tracker_of(&file, key)?;
    let followed: Vec<Value> = ticket_views::followed(&file, key)
        .into_iter()
        .filter(|v| v["provider"] == tracker.as_str())
        .collect();
    let tracker: &str = match tracker.as_str() {
        "jira" => "jira",
        "github" => "github",
        "linear" => "linear",
        "clickup" => "clickup",
        _ => return None,
    };
    let source = source_of(tracker);
    let mut data = json!({
        "project": key,
        "tracker": tracker,
        "prompt": file["prompts"].get(key).or(file.get("prompt")),
        "projectPrompt": file["prompts"].get(key),
        "defaults": ticket_views::defaults_of(&file, key),
    });
    let sites = or_fail!(json, src.sites(source));
    let mut lines = Vec::new();
    let mut views = Vec::new();
    let mut tickets: Vec<(String, Value)> = Vec::new();
    if sites.is_none_or(|s| s.is_empty()) {
        let error = crate::source_fetch::not_connected(source).message;
        for view in &followed {
            let line = format!("{}: {} - {error}", s(&view["name"]), describe(view)?);
            lines.push(line);
            views.push(json!({"name": view["name"], "describe": describe(view)?, "error": error, "connect": source}));
        }
        data["connect"] = json!(source);
    } else {
        // Without the account, no ticket reads as the person's; the list still shows.
        let my_id = provider_me(src, tracker)?.ok().map(|me| me["id"].clone());
        let live = live_sessions(call)?;
        for view in &followed {
            let mut shown = json!({"name": view["name"], "describe": describe(view)?});
            let read = match provider_read(src, view)? {
                Err(f) => {
                    shown["error"] = json!(f.message);
                    if let Some(c) = f.details.as_ref().and_then(|d| d.get("connect")) {
                        shown["connect"] = c.clone();
                    }
                    lines.push(format!(
                        "{}: {} - {}",
                        s(&view["name"]),
                        s(&shown["describe"]),
                        f.message
                    ));
                    views.push(shown);
                    continue;
                }
                Ok(read) => read,
            };
            for ticket in read["tickets"].as_array()? {
                let id = format!("{tracker}:{}", s(&ticket["key"]));
                let at = format!("{}:{id}", s(&ticket["site"]));
                if let Some((_, listed)) = tickets.iter_mut().find(|(w, _)| *w == at) {
                    listed["views"].as_array_mut()?.push(view["name"].clone());
                    continue;
                }
                let mut t = ticket.clone();
                t["id"] = json!(id);
                t["provider"] = json!(tracker);
                t["mine"] = json!(my_id.as_ref().is_some_and(|me| {
                    ticket.get("assigneeId") == Some(me)
                        || ticket["assignees"]
                            .as_array()
                            .is_some_and(|a| a.iter().any(|x| x["id"] == *me))
                }));
                t["views"] = json!([view["name"]]);
                let item = format!("{tracker}:{}", s(&ticket["key"]).replacen('#', "/", 1));
                let sessions: Vec<Value> = live
                    .iter()
                    .filter(|(i, _)| *i == item)
                    .map(|(_, v)| v.clone())
                    .collect();
                t["sessions"] = json!(sessions);
                tickets.push((at, t));
            }
            for k in ["sprints", "note"] {
                if let Some(v) = read.get(k) {
                    shown[k] = v.clone();
                }
            }
            let sprints = shown["sprints"]
                .as_array()
                .map(|l| format!(" [{}]", l.iter().map(s).collect::<Vec<_>>().join(", ")))
                .unwrap_or_default();
            let why = shown["note"]
                .as_str()
                .map(|n| format!(" - {n}"))
                .unwrap_or_default();
            lines.push(format!(
                "{}: {}{sprints}{why}",
                s(&view["name"]),
                s(&shown["describe"])
            ));
            views.push(shown);
        }
    }
    let tickets: Vec<Value> = tickets.into_iter().map(|(_, t)| t).collect();
    let rows: Vec<String> = tickets
        .iter()
        .map(|t| {
            let running: Vec<&str> = t["sessions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| s(&x["project"]))
                .collect();
            let running = if running.is_empty() {
                String::new()
            } else {
                format!("  (running in {})", running.join(", "))
            };
            format!(
                "{}  {}  {}{running}",
                s(&t["key"]),
                s(&t["status"]),
                s(&t["summary"])
            )
        })
        .collect();
    data["views"] = json!(views);
    data["tickets"] = json!(tickets);
    lines.push(String::new());
    lines.push(lines_or(rows, "No tickets."));
    Some(say_data(json, &data, &lines.join("\n")))
}
