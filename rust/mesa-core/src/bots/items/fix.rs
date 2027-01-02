//! The sessions and pull requests that fix a finding: each is kept on the item, and what became of
//! its pull request is read from the forge only when asked (`mesa bots items fixes`).

use std::process::ExitCode;

use serde_json::{Value, json};

use super::{label, position};
use crate::bots::crew::Crew;
use crate::bots::store;
use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::checks::{Which, read};
use crate::prs::reach::{Reached, link::of_url, reached};
use crate::sessions::board::pull_requests::branch_of;
use crate::shared::formats::schema::{Enum, S, Time, list, obj, opt, text};
use crate::tasks::activity;
use crate::tasks::commands::{change, peek};
use crate::tasks::file::is_closed;

pub(crate) fn schema() -> S {
    list(obj(vec![
        ("session", opt(text())),
        ("project", opt(text())),
        ("branch", opt(text())),
        ("url", opt(text())),
        ("state", opt(Enum(&["open", "draft", "merged", "closed"]))),
        // When Mesa first read it as merged.
        ("mergedAt", opt(Time)),
    ]))
}

fn fixes(item: &Value) -> &[Value] {
    item["fixes"].as_array().map_or(&[], Vec::as_slice)
}

/// The branch a session's fix is on: every session in the project's own folder is on the main one.
fn branch(record: &Value) -> Option<&str> {
    branch_of(record)
        .into_iter()
        .chain(record["worktree"]["branch"].as_str())
        .find(|b| !["", "main", "master"].contains(b))
}

/// The record of the session that carries on `fix` now.
fn at_work<'a>(crew: &'a Crew, fix: &'a Value) -> Option<&'a Value> {
    crew.record(crew.heir(fix["session"].as_str()?))
}

/// `mesa bots items fix`: `session` works on a fix of `item`.
pub(super) fn by_session(crew: &Crew, item: &mut Value, session: &str) -> Result<(), Failure> {
    let Some(record) = crew.record(session) else {
        return Err(Failure::new("not_found", format!("no session {session}")));
    };
    if is_closed(item) {
        return Err(Failure::usage(format!("{} is closed", label(item))));
    }
    if fixes(item).iter().any(|f| f["session"] == session) {
        return Ok(());
    }
    let mut fix = json!({"session": session, "project": record["project"]});
    if let Some(branch) = branch(record) {
        fix["branch"] = json!(branch);
    }
    item["fixes"] = json!([fixes(item), &[fix]].concat());
    super::stale::touch(item);
    Ok(())
}

/// `mesa bots items link --fix`: the pull request at `url` fixes `item`.
pub(super) fn by_pull_request(item: &mut Value, url: &str) -> Result<(), Failure> {
    let url = url.trim();
    if of_url(url).is_none() {
        return Err(Failure::usage(format!(
            "--fix takes a pull request of GitHub or Bitbucket, not {url}"
        )));
    }
    if !fixes(item).iter().any(|f| f["url"] == url) {
        item["fixes"] = json!([fixes(item), &[json!({"url": url})]].concat());
        super::stale::touch(item);
    }
    Ok(())
}

/// Where the fix of the open `item` stands, by the newest that still counts: `merged`, which a check
/// has yet to prove, `open` in review, or `started` in a session still there.
pub(super) fn standing(crew: &Crew, item: &Value) -> Option<Value> {
    if is_closed(item) {
        return None;
    }
    fixes(item).iter().rev().find_map(|fix| {
        let url = &fix["url"];
        match fix["state"].as_str() {
            Some("merged") => Some(json!({"state": "merged", "url": url, "at": fix["mergedAt"]})),
            Some("open" | "draft") => Some(json!({"state": "open", "url": url})),
            // One linked and not read yet is taken to be open.
            None if url.is_string() => Some(json!({"state": "open", "url": url})),
            _ => {
                let record = at_work(crew, fix).filter(|r| r["endedAt"].is_null())?;
                Some(json!({"state": "started", "session": record["id"]}))
            }
        }
    })
}

/// Whether the forge may have news of a fix of the open `item`, also of one whose session ended.
pub(super) fn pending(item: &Value) -> bool {
    !is_closed(item) && fixes(item).iter().any(undecided)
}

/// The fixes of `from`, a duplicate of `item`, on `item` too, but one that merged before `item` came
/// back: it did not hold.
pub(super) fn take_over(item: &mut Value, from: &Value) {
    let back = super::outcome::reopened(item).and_then(|e| e["at"].as_str());
    let failed = |f: &Value| f["mergedAt"].as_str().is_some_and(|at| Some(at) < back);
    let (mut all, mut kept) = (Vec::new(), fixes(item).to_vec());
    for fix in fixes(from).iter().filter(|f| !failed(f)) {
        let known = |k: &&mut Value| same(k, fix) || k["url"].is_string() && k["url"] == fix["url"];
        match kept.iter_mut().find(known) {
            // The one that knows its pull request says more.
            Some(known) if known["url"].is_null() => *known = fix.clone(),
            Some(_) => {}
            None => all.push(fix.clone()),
        }
    }
    all.append(&mut kept);
    if !all.is_empty() {
        item["fixes"] = json!(all);
    }
}

/// Takes the fixes that merged from `item`, which came back: they did not hold.
pub(super) fn drop_merged(item: &mut Value) {
    if let Some(fixes) = item.get_mut("fixes").and_then(Value::as_array_mut) {
        fixes.retain(undecided);
    }
}

/// The pull request of `fix` as the forge has it now: `{url, state}`; none when it has none yet.
fn found(call: &Call, crew: &Crew, fix: &Value) -> Result<Option<Value>, Failure> {
    // A session may open another once its first was closed.
    let replaced = fix["state"] == "closed" && fix["session"].is_string();
    let data = if let Some(url) = fix["url"].as_str().filter(|_| !replaced) {
        let Some((provider, repo, number)) = of_url(url) else {
            return Ok(None);
        };
        let at = Reached {
            project: String::new(),
            path: String::new(),
            agent: None,
            provider,
            repo,
        };
        read(&at, &Which::Number(number))?
    } else {
        // The agent may have renamed its branch since.
        let now = at_work(crew, fix)
            .and_then(branch)
            .or(fix["branch"].as_str());
        let (Some(project), Some(branch)) = (fix["project"].as_str(), now) else {
            return Ok(None);
        };
        read(&reached(call, project)?, &Which::Branch(branch))?
    };
    let pr = &data["pr"];
    Ok((!pr.is_null()).then(|| json!({"url": pr["url"], "state": pr["state"]})))
}

/// Whether a `fix` can still change at the forge: a closed pull request may open again.
fn undecided(fix: &Value) -> bool {
    fix["state"] != "merged"
}

fn same(a: &Value, b: &Value) -> bool {
    a["session"] == b["session"] && (a["session"].is_string() || a["url"] == b["url"])
}

/// `mesa bots items fixes`: reads the pull requests that fix the bot's open findings, keeps what
/// became of each, and says which merged.
pub(super) fn refresh(call: &Call) -> Result<ExitCode, Failure> {
    let bot = store::get(call, call.arg("name"))?;
    crate::bots::note::memory::named(call, bot["name"].as_str())?;
    let graph = super::graph(&bot);
    let crew = Crew::load(call)?;
    let (tasks, _) = peek(&super::file(call))?;
    let open = || {
        tasks
            .iter()
            .filter(|t| t["graph"] == graph && activity::is_item(t) && !is_closed(t))
    };
    let mut news = Vec::new();
    let mut failed = Vec::new();
    for item in open() {
        for fix in fixes(item).iter().filter(|f| undecided(f)) {
            match found(call, &crew, fix) {
                Ok(Some(pr)) => news.push((item["id"].clone(), fix.clone(), pr)),
                Ok(None) => {}
                Err(why) => failed.push(json!({"number": item["number"], "message": why.message})),
            }
        }
    }
    if !news.is_empty() {
        let now = crate::shared::state::now_iso();
        change(call, &super::file(call), |mut tasks, gates| {
            for (id, fix, pr) in &news {
                let Ok(at) = position(&tasks, id.as_str().unwrap_or_default()) else {
                    continue;
                };
                let item = &mut tasks[at];
                let kept = item["fixes"].as_array_mut().into_iter().flatten();
                let Some(kept) = kept.into_iter().find(|f| same(f, fix) && undecided(f)) else {
                    continue;
                };
                let known = kept["url"] == pr["url"] && kept["state"] == pr["state"];
                kept["url"] = pr["url"].clone();
                kept["state"] = pr["state"].clone();
                if pr["state"] == "merged" {
                    kept["mergedAt"] = json!(now);
                }
                if !known {
                    super::stale::touch(item);
                }
                super::link(item, pr["url"].as_str().unwrap_or_default())?;
            }
            Ok((tasks, gates, ()))
        })?;
    }
    let (tasks, _) = peek(&super::file(call))?;
    let rows: Vec<Value> = tasks
        .iter()
        .filter(|t| t["graph"] == graph && activity::is_item(t))
        .filter_map(|t| {
            let fix = standing(&crew, t)?;
            Some(json!({"number": t["number"], "title": t["title"], "fix": fix}))
        })
        .collect();
    let mut lines: Vec<String> = rows
        .iter()
        .map(|r| format!("{}  {}", label(r), line(&r["fix"])))
        .collect();
    let unread = |f: &Value| {
        format!(
            "{}  not read: {}",
            label(f),
            f["message"].as_str().unwrap_or_default()
        )
    };
    lines.extend(failed.iter().map(unread));
    if lines.is_empty() {
        lines.push("no fixes of open findings".to_owned());
    }
    let data = json!({"bot": bot["name"], "fixes": rows, "failed": failed});
    Ok(say_data(call.json, &data, &lines.join("\n")))
}

/// A fix in a few words.
pub(super) fn line(fix: &Value) -> String {
    let url = fix["url"].as_str().unwrap_or_default();
    match fix["state"].as_str() {
        Some("merged") => format!("fix merged, waiting for a passing check: {url}"),
        Some("open") => format!("fix in review: {url}"),
        _ => format!(
            "fix started in session {}",
            fix["session"].as_str().unwrap_or_default()
        ),
    }
}
