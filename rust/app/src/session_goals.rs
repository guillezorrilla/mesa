//! vault/mount/session-goals.ts `sessionGoals`: a project's earlier session goals, from the
//! session store, newest first, each linked to its summary note when the vault has one; and
//! `mesa vault goals`.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::dispatch::Call;
use crate::output::Failure;

/// The most characters of a goal the list keeps.
const GOAL_CHARS: usize = 300;
pub const DEFAULT_GOALS: usize = 20;

/// `store.list()`: every record, oldest first; one that does not read fails it (invalid_config).
pub fn list(dir: &Path) -> Option<Result<Vec<Map<String, Value>>, Failure>> {
    let (records, unreadable) = crate::records::scan(dir)?;
    if unreadable > 0 {
        let reason = crate::records::reasons(dir)?.into_iter().next()?;
        return Some(Err(Failure::new("invalid_config", reason)));
    }
    Some(Ok(records))
}

/// `holds`: the vault holds a file at `path`, in its scope; `None` for a link on the way.
fn holds(vault: &str, path: &str) -> Option<bool> {
    if !Path::new(vault).exists() {
        return Some(false);
    }
    Some(crate::vault_save::scope(vault, path)?.unwrap_or(false))
}

/// `sessionGoals(deps, project, {limit, exclude})` with `limit` already checked positive.
pub fn session_goals(
    dir: &Path,
    vault: &str,
    project: &str,
    limit: usize,
    exclude: Option<&str>,
) -> Option<Result<Vec<Value>, Failure>> {
    let records = match list(dir)? {
        Ok(records) => records,
        Err(failure) => return Some(Err(failure)),
    };
    let text = |r: &Map<String, Value>, k: &str| r.get(k).and_then(Value::as_str).map(String::from);
    let mut chosen: Vec<_> = records
        .into_iter()
        .filter(|r| {
            crate::record_scope::session_projects(r)
                .iter()
                .any(|p| p == project)
                && r.get("kind") == Some(&json!("interactive"))
                && text(r, "id").as_deref() != exclude
        })
        .collect();
    for r in &chosen {
        crate::collate::locale_cmp(&text(r, "startedAt")?, &text(r, "id")?)?;
    }
    chosen.sort_by(|a, b| {
        let cmp = |k: &str| {
            crate::collate::locale_cmp(
                &text(b, k).unwrap_or_default(),
                &text(a, k).unwrap_or_default(),
            )
            .unwrap_or(std::cmp::Ordering::Equal)
        };
        cmp("startedAt").then_with(|| cmp("id"))
    });
    let mut goals = Vec::new();
    for r in chosen.into_iter().take(limit) {
        let id = text(&r, "id")?;
        let summary = format!("wiki/sessions/{id}.md");
        let mut g = Map::new();
        g.insert("id".into(), json!(id));
        g.insert("agent".into(), r.get("agent")?.clone());
        g.insert("started".into(), r.get("startedAt")?.clone());
        if let Some(ended) = text(&r, "endedAt").filter(|e| !e.is_empty()) {
            g.insert("ended".into(), json!(ended));
        }
        if let Some(goal) = text(&r, "goal") {
            let goal = crate::open_session::without_brief(&goal);
            g.insert("goal".into(), json!(crate::map::clip(goal, GOAL_CHARS)));
        }
        if holds(vault, &summary)? {
            g.insert("summary".into(), json!(summary));
        }
        goals.push(Value::Object(g));
    }
    Some(Ok(goals))
}

/// The project a vault read is about: the one named, or General with --general (checks.rs
/// refused both and neither), then `known`: a registered one, or General.
pub fn project_of(call: &Call) -> Option<Result<String, ExitCode>> {
    let project = match call.one("project") {
        Some(p) => p.to_owned(),
        None => crate::records::GENERAL_PROJECT.to_owned(),
    };
    if project != crate::records::GENERAL_PROJECT
        && let Err(code) = crate::projects::registered(call, &project)?
    {
        return Some(Err(code));
    }
    Some(Ok(project))
}

/// `mesa vault goals`: the list, or the columns of goalRow, else `no earlier sessions`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let limit = match call.values.value("limit") {
        Some(l) if !crate::checks::whole_number(l) => {
            let message = format!("--limit must be a whole number, not {l}");
            return Some(crate::output::usage_error(json, &message));
        }
        Some(l) => crate::schema::js_trim(l).parse::<usize>().ok()?,
        None => DEFAULT_GOALS,
    };
    let exclude =
        crate::record_scope::caller(call)?.and_then(|r| Some(r.get("id")?.as_str()?.to_owned()));
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let project = match project_of(call)? {
        Ok(p) => p,
        Err(code) => return Some(code),
    };
    if limit < 1 {
        let message = format!("the limit must be a positive whole number, not {limit}");
        return Some(crate::output::usage_error(json, &message));
    }
    let dir = crate::profile::path(call, "sessions")?;
    let goals = match session_goals(
        Path::new(&dir),
        config["vault"].as_str()?,
        &project,
        limit,
        exclude.as_deref(),
    )? {
        Ok(goals) => goals,
        Err(failure) => return Some(failure.answer(json)),
    };
    let rows: Vec<Vec<String>> = goals.iter().map(goal_row).collect();
    let rows: Vec<Vec<&str>> = rows
        .iter()
        .map(|r| r.iter().map(String::as_str).collect())
        .collect();
    let text = if rows.is_empty() {
        "no earlier sessions".to_owned()
    } else {
        crate::columns::columns(&rows).join("\n")
    };
    Some(crate::output::say_data(json, &Value::Array(goals), &text))
}

/// The CLI's `goalRow`: id, agent, started, the goal's first line or `-`, its summary.
pub fn goal_row(g: &Value) -> Vec<String> {
    let field = |k: &str| {
        g.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let goal = g
        .get("goal")
        .and_then(Value::as_str)
        .map_or("-".to_owned(), |t| {
            t.split('\n').next().unwrap_or_default().to_owned()
        });
    vec![
        field("id"),
        field("agent"),
        field("started"),
        goal,
        field("summary"),
    ]
}
