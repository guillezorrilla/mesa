//! tickets/ticket.ts `ticketActions` and the CLI's tickets show, activity, assign, progress,
//! statuses, move and comment (commands/tickets/ticket.ts): one ticket by its id (jira:LC-12,
//! github:owner/repo#12, clickup:DOCK-112, linear:ENG-123) or a bare Jira key, assigned to the
//! person, commented on, or moved to another status, each write with a receipt. Its panel is
//! panel.rs's, and each provider's reads and writes are its own module's.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::receipts::write::{self as receipt_write, Action};
use crate::sources::fetch::{Got, Sources};
use crate::tickets::jira::got;
use crate::tickets::service::or_fail;
use crate::tickets::{clickup, github as github_tickets, jira, linear, panel, views};

/// `qualifiedTicket`: the provider a ticket id such as linear:ENG-123 names, and its key.
pub fn qualified(input: &str) -> Option<(&'static str, &str)> {
    let at = input.find(':').filter(|at| *at > 0)?;
    let named = crate::shared::formats::schema::js_trim(&input[..at]).to_lowercase();
    let id = views::provider_id(&named)?;
    Some((
        id,
        crate::shared::formats::schema::js_trim(&input[at + 1..]),
    ))
}

/// `ticketRef`: the provider a ticket id names and its key, else a bare Jira key.
fn ticket_ref(input: &str) -> (&'static str, &str) {
    qualified(input).unwrap_or(("jira", input))
}

/// The row's `key`: `input` as one of the provider's keys, or a usage error.
fn key_of(provider: &str, input: &str) -> Option<Result<String, Failure>> {
    Some(match provider {
        "jira" => {
            let text = crate::shared::formats::schema::js_trim(input);
            if crate::cli::checks::jira_key(text) {
                Ok(text.to_ascii_uppercase())
            } else {
                Err(Failure::new(
                    "usage",
                    format!("{input} is not a Jira issue key"),
                ))
            }
        }
        "github" => github_tickets::key(input),
        "linear" => linear::key(input),
        _ => return clickup::key(input),
    })
}

/// The ticket `input` names for `bot`, read live: its provider, its key and what the provider says of
/// it; refused when the bot is kept to its projects and it is of none of them.
pub(crate) fn read_for(
    call: &Call,
    bot: &Value,
    input: &str,
    at: Option<&str>,
) -> Result<(&'static str, String, Value), Failure> {
    let unread = || Failure::internal(format!("ticket {input} does not read"));
    let (provider, given) = ticket_ref(input);
    let key = key_of(provider, given).ok_or_else(unread)??;
    let src = Sources::of(call).ok_or_else(unread)?;
    crate::tickets::kept::keep(call, &src, bot, "take", provider, &key, at)?;
    let found = panel::read(&src, provider, &key, at, &[]).ok_or_else(unread)??;
    Ok((provider, key, found))
}

/// The tickets commands on one ticket.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let (provider, given) = ticket_ref(call.arg("key"));
    let key = or_fail!(json, key_of(provider, given));
    let src = Sources::of(call).expect("INFALLIBLE: Sources::of always gives the profile's");
    let at = call.values.value("site");
    if call.name == "tickets show" {
        return panel::show(call, &src, provider, &key, at);
    }
    if call.name == "tickets activity" {
        return crate::tickets::activity::answer(call, &src, provider, &key);
    }
    if call.name == "tickets statuses" {
        let found = or_fail!(json, reachable(&src, provider, &key, at));
        return Some(statuses(json, &key, &found));
    }
    // tickets assign, comment, progress and move.
    if let Err(refused) = crate::tickets::kept::check(call, &src, provider, &key, at) {
        return Some(refused.answer(json));
    }
    write(call, &src, provider, &key, at)
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// The row's `place`: where the ticket is, as its receipt names it.
fn place(src: &Sources, provider: &str, at: Option<&str>) -> Got<String> {
    match provider {
        "jira" => Some(jira::site_of(src, at)?.map(|site| s(&site["name"]).to_owned())),
        "github" => Some(Ok("GitHub".into())),
        "linear" => Some(src.sites("linear")?.map(|sites| {
            let first = sites
                .as_ref()
                .and_then(|x| x.first())
                .and_then(|x| x["name"].as_str());
            first.unwrap_or("Linear").to_owned()
        })),
        _ => clickup::place(src, at),
    }
}

/// The row's `reachable`: the ticket's `status` and its `category`, and in `to` each status it can move
/// to now, in its tracker's order.
fn reachable(src: &Sources, provider: &str, key: &str, at: Option<&str>) -> Got<Value> {
    match provider {
        "jira" => jira::reachable(src, at, key),
        "github" => github_tickets::reachable(src, key),
        "linear" => linear::reachable(src, key),
        _ => clickup::reachable(src, key, at),
    }
}

/// The ticket moved to `next`, one of `from`'s `to`; with none it stays.
fn moved(
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
    from: &Value,
    next: Option<&Value>,
) -> Got<Value> {
    let Some(next) = next else {
        return Some(Ok(json!({"moved": false, "status": from["status"]})));
    };
    let status = got!(match provider {
        "jira" => jira::move_to(src, at, key, next),
        "github" => github_tickets::move_to(src, key, next),
        "linear" => linear::move_to(src, key, next),
        _ => clickup::move_to(src, key, s(&from["in"]), next),
    });
    Some(Ok(json!({"moved": true, "status": status})))
}

/// `progress`: a ticket still to do moved to its tracker's first in-progress status; one already
/// started or done stays.
fn progress(src: &Sources, provider: &str, key: &str, at: Option<&str>) -> Got<Value> {
    // GitHub Issues has no in-progress status: an issue is open or closed, so it stays.
    if provider == "github" {
        return Some(Ok(json!({"moved": false})));
    }
    let from = got!(reachable(src, provider, key, at));
    let next = from["to"]
        .as_array()?
        .iter()
        .find(|to| from["category"] == "new" && to["category"] == "indeterminate");
    moved(src, provider, key, at, &from, next)
}

/// `move`: the ticket moved to the status named `name`, whatever its case; one already there stays.
/// Another tracker's spelling, To Do for Todo, does where only one status has it.
fn move_named(
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
    name: &str,
) -> Got<Value> {
    let from = got!(reachable(src, provider, key, at));
    let same = |status: &Value| views::same(s(status), name);
    if same(&from["status"]) {
        return moved(src, provider, key, at, &from, None);
    }
    let to = from["to"].as_array()?;
    // As packages/core's statusGroupId joins them.
    let bare = |name: &str| {
        let parts = name.split(|c: char| c.is_whitespace() || c == '-' || c == '_');
        parts.collect::<String>().to_lowercase()
    };
    let mut spelled = to.iter().filter(|to| bare(s(&to["name"])) == bare(name));
    let only = spelled.next().filter(|_| spelled.next().is_none());
    if let Some(next) = to.iter().find(|to| same(&to["name"])).or(only) {
        return moved(src, provider, key, at, &from, Some(next));
    }
    let can: Vec<&str> = to.iter().map(|to| s(&to["name"])).collect();
    let rest = if can.is_empty() {
        "to no other status".to_owned()
    } else {
        format!("to {}", can.join(", "))
    };
    Some(Err(Failure::new(
        "usage",
        format!("{key} cannot move to {name} now; it can move {rest}"),
    )))
}

/// `statuses`: what `found` (`reachable`) says, its current status left out of the others.
fn statuses(json: bool, key: &str, found: &Value) -> ExitCode {
    let mut to = found["to"].as_array().cloned().unwrap_or_default();
    to.retain(|x| x["name"] != found["status"]);
    for x in &mut to {
        if let Some(x) = x.as_object_mut() {
            // Jira's `id` is its transition's; a ClickUp status is told by its name.
            let id = x.remove("id");
            let own = x.remove("statusId").or(id);
            x.insert("statusId".into(), own.unwrap_or_else(|| x["name"].clone()));
        }
    }
    let mut lines = vec![format!("{key} is in {}", s(&found["status"]))];
    lines.extend(to.iter().map(|x| s(&x["name"]).to_owned()));
    let data = json!({"key": key, "status": found["status"], "statuses": to});
    say_data(json, &data, &lines.join("\n"))
}

/// `assign`, `comment`, `progress` and `move`: the write through the provider's row, with a receipt when it
/// changed something.
fn write(
    call: &Call,
    src: &Sources,
    provider: &str,
    key: &str,
    at: Option<&str>,
) -> Option<ExitCode> {
    let json = call.json;
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let name = views::provider_name(provider);
    // The recorder's `succeeded`: a vault whose folder does not read takes no receipt, warned.
    let record = |summary: String, outputs: Value| {
        let action = Action {
            kind_type: "action",
            kind: "connection",
            summary,
            project: None,
            inputs: json!({"id": outputs["id"], "where": outputs["where"]}),
            outputs,
            ..Default::default()
        };
        let vault = receipt_write::vault_of(Some(&config))
            .unwrap_or_else(|| Err("no receipt: the vault does not read".into()));
        let argv = crate::cli::dispatch::argv().unwrap_or_default();
        receipt_write::kept(
            vault,
            &crate::profile::context::current(call),
            &argv,
            action,
        )
    };
    let place = or_fail!(json, place(src, provider, at));
    let id = format!("{provider}:{key}");
    let mut outputs = json!({"id": id, "where": place});
    if call.name == "tickets assign" {
        let assignee = or_fail!(
            json,
            match provider {
                "jira" => jira::assign(src, at, key),
                "github" => github_tickets::assign(src, key),
                "linear" => linear::assign(src, key),
                _ => clickup::assign(src, key, at),
            }
        );
        let summary = format!("Assigned {key} to you in {name}");
        let kept = record(summary, outputs);
        let text = format!("Assigned {key} to {assignee}");
        return Some(receipt_write::recorded(
            json,
            json!({"key": key, "assignee": assignee}),
            &text,
            kept,
        ));
    }
    if call.name == "tickets comment" {
        let words = call.arg("text").trim();
        if words.is_empty() {
            let message = "a comment needs some text".to_owned();
            return Some(Failure::new("usage", message).answer(json));
        }
        or_fail!(
            json,
            match provider {
                "jira" => jira::comment(src, at, key, words),
                "github" => github_tickets::comment(src, key, words),
                "linear" => linear::comment(src, key, words),
                _ => clickup::comment(src, key, at, words),
            }
        );
        let text = format!("Commented on {key}");
        let kept = record(format!("{text} in {name}"), outputs);
        return Some(receipt_write::recorded(
            json,
            json!({"key": key}),
            &text,
            kept,
        ));
    }
    let result = or_fail!(
        json,
        if call.name == "tickets move" {
            move_named(src, provider, key, at, call.arg("status"))
        } else {
            progress(src, provider, key, at)
        }
    );
    let mut data = json!({"key": key});
    for (k, v) in result.as_object().into_iter().flatten() {
        data[k] = v.clone();
    }
    let status = data["status"].as_str().map(str::to_owned);
    // One that stayed where it was changed nothing: no receipt.
    let (kept, text) = if data["moved"] == true {
        let status = status.unwrap_or_default();
        outputs["status"] = json!(status);
        let summary = format!("Moved {key} to {status} in {name}");
        (record(summary, outputs), format!("Moved {key} to {status}"))
    } else {
        let tail = status
            .filter(|t| !t.is_empty())
            .map(|t| format!(" in {t}"))
            .unwrap_or_default();
        ((Value::Null, None), format!("{key} stays{tail}"))
    };
    Some(receipt_write::recorded(json, data, &text, kept))
}
