//! `mesa bots items add|set|link|fix|fixes|close|move|reopen|confirm|unseen|comment|attach|hand|check|snooze|seen`: the work a bot owns, each item a Task in the bot's own
//! graph with a number, a title and what done means (tasks/activity.rs keeps what happened to it).
//! The bot's own sessions and the person change them; bots/items/view.rs shows them.

mod comment;
mod duplicate;
pub(crate) mod findings;
pub(crate) mod fix;
pub(crate) mod hand;
pub mod home_activity;
pub(crate) mod outcome;
mod recheck;
pub(crate) mod snooze;
mod stale;
pub mod view;

use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::bots::crew::Crew;
use crate::bots::note::memory;
use crate::bots::several::one_or_each;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::shared::formats::schema::js_trim;
use crate::tasks::activity::{self, is_item};
use crate::tasks::commands::{change, peek};
use crate::tasks::file::{is_closed, is_open, retried, with_states};

pub(crate) const TITLE_CHARS: usize = 200;
const DONE_CHARS: usize = 3_000;
const REASON_CHARS: usize = 500;
const URL_CHARS: usize = 2_000;

pub(crate) fn file(call: &Call) -> PathBuf {
    crate::profile::context::path_of(call, "tasks").into()
}

/// The task graph of `bot`, named by its id so a rename keeps it.
pub(crate) fn graph(bot: &Value) -> String {
    format!("bot-{}", bot["id"].as_str().unwrap_or_default())
}

/// The bot whose item `task` is.
pub(crate) fn bot_of(call: &Call, task: &Value) -> Result<Option<Value>, Failure> {
    if !is_item(task) {
        return Ok(None);
    }
    let bots = store::list(call)?;
    Ok(bots.into_iter().find(|b| task["graph"] == graph(b)))
}

/// The session of the bot whose item `task` is that hears the answer to the gate `by` opened on it.
pub(crate) fn asker_of(call: &Call, task: &Value, by: &Value) -> Result<Option<String>, Failure> {
    let Some(bot) = bot_of(call, task)? else {
        return Ok(None);
    };
    let crew = Crew::load(call)?;
    let name = bot["name"].as_str().unwrap_or_default();
    let asker = crew.asker(name, by.as_str().unwrap_or_default());
    Ok(asker.and_then(|r| r["id"].as_str().map(str::to_owned)))
}

/// The session an item added now is coordinated by: the separate chat it is added in, else the Home.
fn coordinator(call: &Call, bot: &Value) -> Result<Option<String>, Failure> {
    let crew = Crew::load(call)?;
    let caller = crate::profile::context::window_id();
    let chat = caller.as_deref().and_then(|id| crew.chat_of(id));
    let chat = chat.filter(|r| crate::bots::crew::is_separate(r) && r["bot"] == bot["name"]);
    let session = chat.or_else(|| crew.home(bot["name"].as_str().unwrap_or_default()));
    Ok(session.and_then(|r| r["id"].as_str().map(str::to_owned)))
}

/// Where the item `id` is in `tasks`: by its number, with or without #, or its task's id.
pub(crate) fn position(tasks: &[Value], id: &str) -> Result<usize, Failure> {
    let number = id.strip_prefix('#').unwrap_or(id).parse::<u64>().ok();
    let named = |t: &Value| t["id"] == id || number.is_some() && t["number"].as_u64() == number;
    let found = tasks.iter().position(|t| is_item(t) && named(t));
    found.ok_or_else(|| {
        Failure::new(
            "not_found",
            format!("no item {id}; see mesa bots items <name>"),
        )
    })
}

/// `text` without its outer space; refused when empty or longer than `max`.
pub(crate) fn checked(text: &str, what: &str, max: usize) -> Result<String, Failure> {
    let text = js_trim(text);
    let chars = text.chars().count();
    if chars == 0 {
        return Err(Failure::usage(format!("{what} is empty")));
    }
    if chars > max {
        return Err(Failure::usage(format!(
            "{what} has at most {max} characters, not {chars}"
        )));
    }
    Ok(text.to_owned())
}

fn title(text: &str) -> Result<String, Failure> {
    checked(
        &crate::shared::text::one_line::one_line(text),
        "a title",
        TITLE_CHARS,
    )
}

/// The goal of a worker started on `item`.
fn spec(item: &Value) -> Value {
    let text = |key: &str| item[key].as_str().unwrap_or_default();
    match text("doneMeans") {
        "" => json!(text("title")),
        done => json!(format!("{}\n\nDone means: {done}", text("title"))),
    }
}

pub(crate) fn answer(call: &Call) -> Result<ExitCode, Failure> {
    match call.name.as_str() {
        "bots items add" => add(call),
        "bots items set" => edit(call, |item, gates| {
            let value = call.arg("value");
            match call.arg("key") {
                "title" => item["title"] = json!(title(value)?),
                "done" => {
                    item["doneMeans"] = json!(checked(value, "what done means", DONE_CHARS)?);
                }
                "next" => {
                    stale::touch(item);
                    return findings::next(item, value);
                }
                "kind" => return findings::kind(item, value),
                "state" => {
                    let ends = matches!(value, "succeeded" | "failed" | "cancelled");
                    if ends && !is_closed(item) {
                        outcome::answered(item, gates, call)?;
                    }
                    return move_to(item, gates, value);
                }
                key => {
                    return Err(Failure::usage(format!(
                        "set title, done, next, kind or state, not {key}"
                    )));
                }
            }
            item["spec"] = spec(item);
            stale::touch(item);
            Ok(())
        }),
        "bots items link" => edit(call, |item, _| {
            if call.values.given("fix") {
                fix::by_pull_request(item, call.arg("url"))?;
            }
            link(item, call.arg("url"))
        }),
        "bots items fix" => {
            let crew = Crew::load(call)?;
            edit(call, |item, _| {
                fix::by_session(&crew, item, call.arg("session"))
            })
        }
        "bots items fixes" => fix::refresh(call),
        "bots items close" => one_or_each(call, "id", |id| {
            changed(call, id, |tasks, at, gates| {
                let into = duplicate::other(tasks, at, call)?;
                outcome::answered(&tasks[at], gates, call)?;
                outcome::end(&mut tasks[at], call)?;
                into.map_or(Ok(()), |into| duplicate::merge(tasks, at, into))
            })
        }),
        "bots items move" => one_or_each(call, "id", |id| {
            changed(call, id, |tasks, at, gates| {
                sort_to(&mut tasks[at], gates, call.arg("to"))
            })
        }),
        "bots items reopen" => outcome::reopen(call),
        "bots items confirm" => edit(call, |item, _| {
            recheck::open_finding(call, item)?;
            recheck::confirm(call, item)
        }),
        "bots items unseen" => {
            let crew = Crew::load(call)?;
            edit(call, |item, _| {
                recheck::open_finding(call, item)?;
                recheck::unseen(&crew, item)
            })
        }
        "bots items comment" => comment::comment(call),
        "bots items attach" => comment::attach(call),
        "bots items hand" => hand::hand(call),
        // The rest is the person's only: bots/crew/guard.rs.
        "bots items check" => recheck::check(call),
        "bots items snooze" => one_or_each(call, "id", |id| {
            changed(call, id, |tasks, at, _| snooze::set(&mut tasks[at], call))
        }),
        "bots items seen" => edit(call, |item, _| {
            item["seen"] = json!(activity::entries(item).len());
            Ok(())
        }),
        name => Err(Failure::usage(format!("unknown command: {name}"))),
    }
}

pub(crate) fn label(item: &Value) -> String {
    format!("#{}", item["number"])
}

fn add(call: &Call) -> Result<ExitCode, Failure> {
    let name = memory::named(call, Some(call.arg("name")))?;
    let bot = store::get(call, &name)?;
    let graph = graph(&bot);
    let title = title(call.arg("title"))?;
    let done = checked(call.flag("done"), "what done means", DONE_CHARS)?;
    let wanted = crate::tasks::create::comma_list(call.values.value("deps").unwrap_or_default());
    let id = format!("t-{}", crate::tasks::create::short_id());
    let mut item = json!({"id": id, "graph": graph, "deps": [], "state": "pending",
        "createdAt": crate::shared::state::now_iso(), "title": title, "doneMeans": done});
    if let Some(step) = call.values.value("next") {
        item["itemKind"] = json!("finding");
        findings::next(&mut item, step)?;
    }
    item["spec"] = spec(&item);
    if let Some(session) = coordinator(call, &bot)? {
        item["coordinator"] = json!(session);
    }
    change(call, &file(call), |mut tasks, gates| {
        let mut deps: Vec<Value> = Vec::new();
        for dep in &wanted {
            let on = &tasks[position(&tasks, dep)?];
            if on["graph"] != graph {
                return Err(Failure::usage(format!(
                    "{} is not an item of {name}",
                    label(on)
                )));
            }
            if !deps.contains(&on["id"]) {
                deps.push(on["id"].clone());
            }
        }
        item["deps"] = json!(deps);
        tasks.push(item);
        let mut tasks = with_states(tasks);
        if let Some(mut item) = tasks.pop() {
            activity::begin(&mut item, &tasks, &title);
            tasks.push(item);
        }
        Ok((tasks, gates, ()))
    })?;
    view::said(call, &id)
}

/// The task id of the item `id`, for its bot's own sessions and the person.
fn owned(call: &Call, id: &str) -> Result<String, Failure> {
    let (tasks, _) = peek(&file(call))?;
    let item = &tasks[position(&tasks, id)?];
    let Some(bot) = bot_of(call, item)? else {
        return Err(Failure::new(
            "not_found",
            format!("the bot of {} was removed", label(item)),
        ));
    };
    memory::named(call, bot["name"].as_str())?;
    Ok(item["id"].as_str().unwrap_or_default().to_owned())
}

/// `f` on the item the command names, for its bot's own sessions and the person.
fn edit(
    call: &Call,
    f: impl FnOnce(&mut Value, &[Value]) -> Result<(), Failure>,
) -> Result<ExitCode, Failure> {
    let (row, line) = changed(call, call.arg("id"), |tasks, at, gates| {
        f(&mut tasks[at], gates)
    })?;
    Ok(say_data(call.json, &row, &line))
}

/// `f` on the item `id`, and its row and line then. `f` gets every item and where that one is, as a
/// change may reach another too.
fn changed(
    call: &Call,
    id: &str,
    f: impl FnOnce(&mut [Value], usize, &[Value]) -> Result<(), Failure>,
) -> Result<(Value, String), Failure> {
    let id = owned(call, id)?;
    change(call, &file(call), |mut tasks, gates| {
        let at = position(&tasks, &id)?;
        f(&mut tasks, at, &gates)?;
        Ok((with_states(tasks), gates, ()))
    })?;
    view::row_of(call, &id)
}

/// Refuses to move an item under the worker that is on it.
fn free(item: &Value) -> Result<(), Failure> {
    if item["state"] != "queued" && (item["state"] != "running" || item.get("startedAt").is_none())
    {
        return Ok(());
    }
    let worker = item["worker"].as_str().unwrap_or("<worker>");
    Err(Failure::usage(format!(
        "{} has a worker on it; stop it first: mesa stop {worker}",
        label(item)
    )))
}

fn close(item: &mut Value, state: &str, reason: Option<String>) {
    item["state"] = json!(state);
    if let Some(task) = item.as_object_mut() {
        task.shift_remove("reason");
        task.shift_remove("outcome");
        task.shift_remove("duplicateOf");
    }
    if let Some(reason) = reason {
        item["reason"] = json!(reason);
    }
}

fn move_to(item: &mut Value, gates: &[Value], state: &str) -> Result<(), Failure> {
    free(item)?;
    if item["state"] != state {
        outcome::may_return(item)?;
    }
    match state {
        "pending" if is_open(item) => {}
        "pending" => {
            *item = retried(item.clone());
        }
        "running" if item["state"] == "running" => {}
        "running" => {
            let id = item["id"].as_str().unwrap_or_default();
            crate::tasks::start::claimable(std::slice::from_ref(item), gates, id)?;
            item["state"] = json!("running");
        }
        "succeeded" | "failed" | "cancelled" if item["state"] == state => {}
        "succeeded" | "failed" | "cancelled" => close(item, state, None),
        _ => {
            let message =
                format!("a state is pending, running, succeeded, failed or cancelled, not {state}");
            return Err(Failure::usage(message));
        }
    }
    Ok(())
}

/// `mesa bots items move`: the open item in another of the open groups. An end is `close`'s to give.
fn sort_to(item: &mut Value, gates: &[Value], to: &str) -> Result<(), Failure> {
    if is_closed(item) {
        return Err(Failure::usage(format!(
            "{} is closed; open it again to move it: mesa bots items reopen {}",
            label(item),
            item["number"]
        )));
    }
    match to {
        "running" => move_to(item, gates, to),
        "planned" | "finding" => {
            move_to(item, gates, "pending")?;
            findings::kind(item, to)
        }
        _ => Err(Failure::usage(format!(
            "move to planned, finding or running, not {to}"
        ))),
    }
}

fn link(item: &mut Value, url: &str) -> Result<(), Failure> {
    let url = checked(url, "the link", URL_CHARS)?;
    if !crate::shared::formats::https_url::https_url(&url) {
        return Err(Failure::usage(format!("a link is an https URL, not {url}")));
    }
    let links = item["links"].as_array().cloned().unwrap_or_default();
    if links.iter().any(|l| l["url"] == url) {
        return Ok(());
    }
    let kind = link_kind(&url);
    item["links"] = json!([links, vec![json!({"url": url, "kind": kind})]].concat());
    let entry = json!({"at": crate::shared::state::now_iso(), "kind": "link",
        "by": activity::actor(), "url": url, "link": kind});
    activity::add(item, entry);
    Ok(())
}

/// What an https `url` points at, by the paths of the forges and trackers Mesa reads.
fn link_kind(url: &str) -> &'static str {
    let plain = url.split(['?', '#']).next().unwrap_or_default();
    let mut parts = plain.split('/').skip(2);
    let host = parts.next().unwrap_or_default().to_lowercase();
    let path: Vec<&str> = parts.collect();
    let numbered = |word: &str| {
        path.windows(2)
            .any(|p| p[0] == word && p[1].parse::<u64>().is_ok())
    };
    if numbered("pull") || numbered("pull-requests") {
        return "pull-request";
    }
    let jira = path
        .windows(2)
        .any(|p| p[0] == "browse" && crate::cli::checks::jira_key(p[1]));
    let ticket = jira
        || numbered("issues")
        || host == "app.clickup.com" && path.first() == Some(&"t")
        || host == "linear.app" && path.get(1) == Some(&"issue");
    if ticket { "ticket" } else { "link" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_says_what_it_points_at() {
        for (url, kind) in [
            (
                "https://github.com/acme/web/pull/1287/files#r1",
                "pull-request",
            ),
            (
                "https://bitbucket.org/acme/web/pull-requests/4",
                "pull-request",
            ),
            ("https://acme.atlassian.net/browse/LC-12", "ticket"),
            ("https://github.com/acme/web/issues/7?x=1", "ticket"),
            ("https://app.clickup.com/t/86a1", "ticket"),
            ("https://linear.app/acme/issue/ENG-1/tides", "ticket"),
            ("https://example.com/browse/tides", "link"),
        ] {
            assert_eq!(link_kind(url), kind, "{url}");
        }
    }

    #[test]
    fn an_item_is_named_by_number_or_id() {
        let tasks = [json!({"id": "t-41"}), json!({"id": "t-a", "number": 41})];
        for id in ["41", "#41", "t-a"] {
            assert_eq!(position(&tasks, id).ok(), Some(1), "{id}");
        }
        assert!(position(&tasks, "t-41").is_err() && position(&tasks, "4").is_err());
    }
}
