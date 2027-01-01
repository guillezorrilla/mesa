//! vault/mount/session-goals.ts `sessionGoals`: a project's earlier session goals, from the
//! session store, newest first, each linked to its summary note when the vault has one; and
//! `mesa vault goals`.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;

/// The most characters of a goal the list keeps.
const GOAL_CHARS: usize = 300;
pub const DEFAULT_GOALS: usize = 20;

/// `holds`: the vault holds a file at `path`, in its scope; a link on the way holds none.
fn holds(vault: &str, path: &str) -> bool {
    Path::new(vault).exists() && crate::vault::save::scope(vault, path) == Some(Ok(true))
}

/// `sessionGoals(deps, project, {limit, exclude})` with `limit` already checked positive.
pub fn session_goals(
    dir: &Path,
    vault: &str,
    project: &str,
    limit: usize,
    exclude: Option<&str>,
) -> Option<Result<Vec<Value>, Failure>> {
    Some(goals(dir, vault, project, limit, exclude))
}

/// `session_goals` as a Result.
pub fn goals(
    dir: &Path,
    vault: &str,
    project: &str,
    limit: usize,
    exclude: Option<&str>,
) -> Result<Vec<Value>, Failure> {
    let records = crate::sessions::record::store::listed(dir)?;
    let text = |r: &Map<String, Value>, k: &str| r.get(k).and_then(Value::as_str).map(String::from);
    let mut chosen: Vec<_> = records
        .into_iter()
        .filter(|r| {
            crate::receipts::record_scope::session_projects(r)
                .iter()
                .any(|p| p == project)
                && r.get("kind") == Some(&json!("interactive"))
                && text(r, "id").as_deref() != exclude
        })
        .collect();
    // A record that reads has its id, agent and startedAt (StoredRecordSchema).
    chosen.sort_by(|a, b| {
        let cmp = |k: &str| {
            crate::shared::text::collate::locale_cmp(
                &text(b, k).unwrap_or_default(),
                &text(a, k).unwrap_or_default(),
            )
        };
        cmp("startedAt").then_with(|| cmp("id"))
    });
    let mut goals = Vec::new();
    for r in chosen.into_iter().take(limit) {
        let id = text(&r, "id").unwrap_or_default();
        let summary = format!("wiki/sessions/{id}.md");
        let mut g = Map::new();
        g.insert("id".into(), json!(id));
        g.insert("agent".into(), r.get("agent").cloned().unwrap_or_default());
        g.insert(
            "started".into(),
            r.get("startedAt").cloned().unwrap_or_default(),
        );
        if let Some(ended) = text(&r, "endedAt").filter(|e| !e.is_empty()) {
            g.insert("ended".into(), json!(ended));
        }
        if let Some(goal) = text(&r, "goal") {
            let goal = crate::sessions::start::open::without_brief(&goal);
            g.insert(
                "goal".into(),
                json!(crate::vault::map::clip(goal, GOAL_CHARS)),
            );
        }
        if holds(vault, &summary) {
            g.insert("summary".into(), json!(summary));
        }
        goals.push(Value::Object(g));
    }
    Ok(goals)
}

/// The project a vault read is about: the one named, or General with --general (cli/checks.rs
/// refused both and neither), then `known`: a registered one, or General.
pub fn project_of(call: &Call) -> Result<String, ExitCode> {
    let project = match call.one("project") {
        Some(p) => p.to_owned(),
        None => crate::sessions::record::store::GENERAL_PROJECT.to_owned(),
    };
    if project != crate::sessions::record::store::GENERAL_PROJECT {
        crate::projects::registry::registered(call, &project)?;
    }
    crate::bots::projects::keep_caller(call, &project, "read the vault's overview")
        .map_err(|failure| failure.answer(call.json))?;
    Ok(project)
}

/// `callerOf(...).session?.id`: the id of this profile's session whose window this runs in;
/// its record not reading is what core's find throws.
pub fn caller_id(call: &Call) -> Result<Option<String>, ExitCode> {
    match crate::receipts::record_scope::caller(call) {
        Some(record) => Ok(record.and_then(|r| Some(r.get("id")?.as_str()?.to_owned()))),
        None => {
            let id = crate::profile::context::window_id().unwrap_or_default();
            let sessions = crate::profile::context::path_of(call, "sessions");
            let file = Path::new(&sessions).join(format!("{id}.json"));
            Err(crate::profile::fresh::unread(&file).answer(call.json))
        }
    }
}

/// `mesa vault goals`: the list, or the columns of goalRow, else `no earlier sessions`.
pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let limit = match call.values.value("limit") {
        Some(l) if !crate::cli::checks::whole_number(l) => {
            let message = format!("--limit must be a whole number, not {l}");
            return Some(crate::cli::output::usage_error(json, &message));
        }
        // whole_number checked it; one past usize is no limit at all.
        Some(l) => crate::shared::formats::schema::js_trim(l)
            .parse::<usize>()
            .unwrap_or(usize::MAX),
        None => DEFAULT_GOALS,
    };
    let exclude = match caller_id(call) {
        Ok(id) => id,
        Err(code) => return Some(code),
    };
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let project = match project_of(call) {
        Ok(p) => p,
        Err(code) => return Some(code),
    };
    if limit < 1 {
        let message = format!("the limit must be a positive whole number, not {limit}");
        return Some(crate::cli::output::usage_error(json, &message));
    }
    let dir = crate::profile::context::path_of(call, "sessions");
    // ConfigSchema requires the vault.
    let goals = match goals(
        Path::new(&dir),
        config["vault"].as_str().unwrap_or_default(),
        &project,
        limit,
        exclude.as_deref(),
    ) {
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
        crate::cli::columns::columns(&rows).join("\n")
    };
    Some(crate::cli::output::say_data(
        json,
        &Value::Array(goals),
        &text,
    ))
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
