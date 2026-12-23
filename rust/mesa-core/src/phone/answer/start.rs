//! packages/core/src/phone/serve/start.ts and tickets.ts: a session started from the phone (`mesa
//! open`, its goal past the guardrail first), a project's followed tickets, one ticket cut for a
//! phone, a ticket assigned to the person, and a conversation adopted; each through the owner its
//! `mesa` command uses (sessions/start/open_command.rs, tickets/service.rs, tickets/item.rs, sessions/start/adopt.rs).

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::phone::answer::{command, run};

/// How much of a ticket the phone gets.
const DESCRIPTION_CHARS: usize = 8_000;
const COMMENTS: usize = 5;
const COMMENT_CHARS: usize = 1_500;

/// Answers a start call this module owns; `None` for any other.
pub fn answer(call: &Call, asked: &Value) -> Option<Result<Value, String>> {
    let text = |k: &str| asked[k].as_str().unwrap_or_default();
    let site = asked["site"].as_str().map(|s| format!("--site={s}"));
    let with_site = |words: &[&'static str]| {
        let mut words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
        words.extend(site.clone());
        words
    };
    Some(match asked["method"].as_str()? {
        "start" => start(call, asked),
        "tickets" => command(call, &["tickets"], &[text("project")]).map(|t| phone_tickets(&t)),
        "ticket" => {
            let words = with_site(&["tickets", "show"]);
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            command(call, &words, &[text("id")]).map(|t| phone_ticket(&t))
        }
        "assign" => {
            let words = with_site(&["tickets", "assign"]);
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            command(call, &words, &[text("id")])
                .map(|a| json!({"assignee": a.get("result").unwrap_or(&a)["assignee"]}))
        }
        "adopt" => {
            let project = asked["project"].as_str().map(|p| format!("--project={p}"));
            let mut words = vec!["adopt"];
            words.extend(project.as_deref());
            command(call, &words, &[text("id")]).map(|a| {
                let record = a.get("result").map_or(&a, |r| r.get("record").unwrap_or(r));
                json!({"session": record["id"]})
            })
        }
        _ => return None,
    })
}

/// start.ts `start`: `mesa open` with no parent, its goal past the guardrail (`yes` past an
/// ask), or the guardrail's ask or block, which opens nothing. A ticket's start imports it with
/// no Write notes run.
fn start(call: &Call, asked: &Value) -> Result<Value, String> {
    let text = |k: &str| asked[k].as_str();
    let mut words = vec!["open".to_owned(), "--no-parent".to_owned()];
    let goal = text("goal").unwrap_or_default();
    if !crate::shared::formats::schema::js_trim(goal).is_empty() {
        words.push(format!("--goal={goal}"));
    }
    if let Some(agent) = text("agent").filter(|a| !a.is_empty()) {
        words.push(format!("--agent={agent}"));
    }
    match text("place") {
        Some("worktree") => match text("branch")
            .map(crate::shared::formats::schema::js_trim)
            .filter(|b| !b.is_empty())
        {
            Some(branch) => words.push(format!("--branch={branch}")),
            None => words.push("--worktree".into()),
        },
        Some("existing") => {
            if let Some(checkout) = text("checkout").filter(|c| !c.is_empty()) {
                words.push(format!("--checkout={checkout}"));
            }
        }
        _ => {}
    }
    if let Some(after) = text("after").filter(|a| !a.is_empty()) {
        words.push(format!("--after={after}"));
    }
    if let Some(from) = text("from").filter(|f| !f.is_empty()) {
        words.push(format!("--from={from}"));
        words.push("--no-notes".into());
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let yes = if asked["yes"] == true { "yes" } else { "no" };
    let project = text("project").unwrap_or_default();
    match run(call, &words, &[project], &[("guardrail", yes)]) {
        Ok(opened) => {
            let record = opened.get("result").unwrap_or(&opened);
            Ok(json!({"status": "started", "session": record["id"]}))
        }
        Err(e) if e["code"] == "guardrail_blocked" => {
            let check = &e["details"];
            let status = if check["verdict"] == "block" {
                "blocked"
            } else {
                "ask"
            };
            Ok(json!({"status": status, "reason": check["reason"]}))
        }
        Err(e) => Err(crate::sessions::host::client::js_string(&e["message"])),
    }
}

/// tickets.ts `phoneTickets`: a project's followed views and tickets as its list shows them.
fn phone_tickets(read: &Value) -> Value {
    let list = |k: &str| read[k].as_array().cloned().unwrap_or_default();
    let views: Vec<Value> = list("views")
        .iter()
        .map(|v| {
            let mut view = json!({"name": v["name"]});
            for key in ["note", "error"] {
                if crate::shared::formats::js_json::truthy(&v[key]) {
                    view[key] = v[key].clone();
                }
            }
            view
        })
        .collect();
    let tickets: Vec<Value> = list("tickets")
        .iter()
        .map(|t| {
            let mut ticket = json!({"id": t["id"], "key": t["key"], "summary": t["summary"],
                "status": t["status"], "category": t["category"]});
            if crate::shared::formats::js_json::truthy(&t["assignee"]) {
                ticket["assignee"] = t["assignee"].clone();
            }
            ticket["mine"] = t["mine"].clone();
            ticket["url"] = t["url"].clone();
            if crate::shared::formats::js_json::truthy(&t["site"]) {
                ticket["site"] = t["site"].clone();
            }
            ticket["sessions"] = session_ids(t);
            ticket["views"] = t["views"].clone();
            ticket
        })
        .collect();
    json!({"views": views, "tickets": tickets})
}

fn session_ids(t: &Value) -> Value {
    t["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| s["id"].clone())
        .collect()
}

/// tickets.ts `phoneTicket`: one ticket, its description and newest comments cut for a phone.
fn phone_ticket(t: &Value) -> Value {
    let assignees: Vec<Value> = match t.get("assignees").and_then(Value::as_array) {
        Some(all) => all.iter().map(|a| a["name"].clone()).collect(),
        None if crate::shared::formats::js_json::truthy(&t["assignee"]) => {
            vec![t["assignee"]["name"].clone()]
        }
        None => Vec::new(),
    };
    let comments = t["comments"].as_array().cloned().unwrap_or_default();
    let newest: Vec<Value> = comments
        .iter()
        .skip(comments.len().saturating_sub(COMMENTS))
        .map(|c| {
            json!({"author": c["author"], "at": c["created"],
            "text": crate::vault::map::clip(c["markdown"].as_str().unwrap_or_default(), COMMENT_CHARS)})
        })
        .collect();
    let status = match &t["status"] {
        Value::Null => json!(""),
        status => status.clone(),
    };
    json!({"id": t["id"], "key": t["key"], "summary": t["summary"], "status": status,
        "url": t["url"], "mine": t["mine"], "assignees": assignees,
        "description": crate::vault::map::clip(t["description"].as_str().unwrap_or_default(), DESCRIPTION_CHARS),
        "comments": newest, "sessions": session_ids(t)})
}
