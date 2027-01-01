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

fn branch(record: &Value) -> Option<&str> {
    let own = record["worktree"]["branch"].as_str();
    own.or(record["gitBranch"].as_str())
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
    }
    Ok(())
}

/// Where the fix of the open `item` stands: `merged`, which a check has yet to prove, `open` in
/// review, or `started` in a session still there.
pub(super) fn standing(crew: &Crew, item: &Value) -> Option<Value> {
    if is_closed(item) {
        return None;
    }
    let all = fixes(item);
    let last = |states: &[&str]| {
        let state = |f: &&Value| f["state"].as_str().is_some_and(|s| states.contains(&s));
        all.iter().rev().find(state)
    };
    if let Some(fix) = last(&["merged"]) {
        return Some(json!({"state": "merged", "url": fix["url"], "at": fix["mergedAt"]}));
    }
    // One linked and not read yet is taken to be open.
    let unread = || {
        all.iter()
            .rev()
            .find(|f| f["state"].is_null() && f["url"].is_string())
    };
    if let Some(fix) = last(&["open", "draft"]).or_else(unread) {
        return Some(json!({"state": "open", "url": fix["url"]}));
    }
    let working = all.iter().rev().find(|f| {
        let record = f["session"].as_str().and_then(|id| crew.record(id));
        f["state"].is_null() && record.is_some_and(|r| r["endedAt"].is_null())
    })?;
    Some(json!({"state": "started", "session": working["session"]}))
}

/// The pull request of `fix` as the forge has it now: `{url, state}`; none when it has none yet.
fn found(call: &Call, crew: &Crew, fix: &Value) -> Result<Option<Value>, Failure> {
    let data = if let Some(url) = fix["url"].as_str() {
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
        let record = fix["session"].as_str().and_then(|id| crew.record(id));
        // The agent may have renamed its branch since.
        let now = record.and_then(branch).or(fix["branch"].as_str());
        let (Some(project), Some(branch)) = (fix["project"].as_str(), now) else {
            return Ok(None);
        };
        read(&reached(call, project)?, &Which::Branch(branch))?
    };
    let pr = &data["pr"];
    Ok((!pr.is_null()).then(|| json!({"url": pr["url"], "state": pr["state"]})))
}

/// Whether a `fix` can still change at the forge.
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
                kept["url"] = pr["url"].clone();
                kept["state"] = pr["state"].clone();
                if pr["state"] == "merged" {
                    kept["mergedAt"] = json!(now);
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
