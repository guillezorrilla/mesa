//! `mesa prs checks`: the pull request of a branch (or one by its number) as the Checks panel shows
//! it: its state, each check on its head with where its log is, and every comment on it.

use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::prs::drafts::place::place;
use crate::prs::reach::Reached;
use crate::prs::reach::failure::unwrap;

mod bitbucket;
mod github;
pub mod log;
pub(super) mod row;
pub mod send;

use row::{order_checks, rolled_up};

/// Which pull request is meant: the newest of a branch, an open one first, or one by its number.
pub(crate) enum Which<'a> {
    Branch(&'a str),
    Number(f64),
}

/// What a provider says of one pull request.
struct Found {
    /// `{number, title, url, state, branch, base}`; the state is `open`, `draft`, `merged` or
    /// `closed`.
    pr: Value,
    /// `{name, state, url?, log?, seconds?, steps?}`; `log` is what `mesa prs log` takes, and
    /// `steps` are a Bitbucket pipeline's, each a check itself.
    checks: Vec<Value>,
    /// `{id, author, bot, path, line, url?, body, at, resolved, replies}`.
    comments: Vec<Value>,
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let which = match call.one("number") {
        Some(n) => Which::Number(crate::prs::reach::number(n)),
        None => Which::Branch(call.values.value("branch")?),
    };
    let read =
        crate::prs::reach::reach(call, call.one("project")?)?.and_then(|at| read(&at, &which));
    Some(match read {
        Ok(data) => say_data(call.json, &data, &text(&data)),
        Err(failure) => failure.answer(call.json),
    })
}

/// The pull request `which` of the project reached; `pr` is null when the branch has none.
pub(crate) fn read(at: &Reached, which: &Which) -> Result<Value, Failure> {
    let found = match at.provider {
        "github" => github::read(&at.repo, which),
        _ => bitbucket::read(&at.repo, which),
    };
    let mut data = json!({"project": at.project, "provider": at.provider, "pr": null,
        "state": null, "checks": [], "comments": []});
    if let Some(found) = unwrap(at.cli(), found)? {
        let checks = order_checks(found.checks);
        data["pr"] = found.pr;
        data["state"] = rolled_up(&checks);
        data["checks"] = json!(checks);
        data["comments"] = json!(found.comments);
    }
    Ok(data)
}

fn rows<'a>(of: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    of[key].as_array().into_iter().flatten()
}

/// The CLI's text: the pull request, its checks and its comments, the open ones first.
fn text(data: &Value) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let pr = &data["pr"];
    if pr.is_null() {
        return "No pull request from this branch yet.".into();
    }
    let mut lines = vec![
        format!(
            "#{} {} ({})",
            pr["number"],
            s(&pr["title"]),
            s(&pr["state"])
        ),
        s(&pr["url"]),
        String::new(),
        "Checks:".into(),
    ];
    let line = |c: &Value, indent: &str| {
        let log = c["log"].as_str().map(|l| format!("  log {l}"));
        format!(
            "{indent}{}  {}{}",
            s(&c["state"]),
            s(&c["name"]),
            log.unwrap_or_default()
        )
    };
    for c in rows(data, "checks") {
        lines.push(line(c, "  "));
        lines.extend(rows(c, "steps").map(|step| line(step, "    ")));
    }
    if rows(data, "checks").next().is_none() {
        lines.push("  none".into());
    }
    lines.extend([String::new(), "Comments:".into()]);
    let (done, open): (Vec<&Value>, Vec<&Value>) =
        rows(data, "comments").partition(|c| c["resolved"] == true);
    if done.is_empty() && open.is_empty() {
        lines.push("  none".into());
    }
    for c in open.into_iter().chain(done) {
        let state = if c["resolved"] == true {
            "resolved"
        } else {
            "open"
        };
        let on = if c["path"].is_null() {
            "the pull request".into()
        } else {
            place(c)
        };
        let first = c["body"].as_str().unwrap_or_default().lines().next();
        lines.push(format!(
            "  {state}  {}  {}  {on}  {}",
            s(&c["id"]),
            s(&c["author"]),
            first.unwrap_or_default()
        ));
    }
    lines.join("\n")
}

/// Seconds from `from` to `to`, both ISO times; null when one is missing.
fn seconds(from: &Value, to: &Value) -> Value {
    let ms = |v: &Value| {
        v.as_str()
            .and_then(crate::shared::formats::schema::iso_offset_ms)
    };
    match (ms(from), ms(to)) {
        (Some(from), Some(to)) if to >= from => json!((to - from) / 1000),
        _ => Value::Null,
    }
}
