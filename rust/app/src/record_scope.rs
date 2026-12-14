//! receipts/record-scope.ts `recordScope`: whom a kept record belongs to, the project and
//! session given, the session defaulting to the Caller when it is on that project, and the
//! Caller as the actor.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::dispatch::Call;
use crate::output::Failure;

/// A session record as the store reads it.
pub type Record = Map<String, Value>;

/// Whom a record belongs to; each part only when there is one.
pub struct Scope {
    pub project: Option<String>,
    pub session: Option<Record>,
    pub actor: Option<Record>,
}

impl Scope {
    pub fn session_id(&self) -> Option<String> {
        id(self.session.as_ref())
    }
    pub fn actor_id(&self) -> Option<String> {
        id(self.actor.as_ref())
    }
    /// `recordAgent(session)`: its agent, none for a terminal.
    pub fn agent(&self) -> Option<String> {
        let agent = self.session.as_ref()?.get("agent")?.as_str()?;
        (agent != "terminal").then(|| agent.to_owned())
    }
}

fn id(r: Option<&Record>) -> Option<String> {
    Some(r?.get("id")?.as_str()?.to_owned())
}

/// The profile's sessions folder.
fn sessions(call: &Call) -> PathBuf {
    PathBuf::from(crate::profile::path_of(call, "sessions"))
}

/// `callerOf(...).session`: this profile's session whose window this runs in.
pub fn caller(call: &Call) -> Option<Option<Record>> {
    caller_found(call).ok()
}

/// `callerOf(...).session`, or what store.find throws for its record.
pub fn caller_found(call: &Call) -> Result<Option<Record>, Failure> {
    let profile = crate::profile::current(call);
    let dir = sessions(call);
    match crate::records::caller(&profile, &dir) {
        Some((found, _)) => Ok(found),
        None => find(&dir, &crate::profile::window_id().unwrap_or_default()),
    }
}

/// store.ts `get(id)`: the record, or what it throws: not_found for an id that names no
/// session here, invalid_config for a file that does not read (in records.rs `reasons`' words,
/// else `not valid JSON`).
pub fn record(dir: &Path, id: &str) -> Result<Record, Failure> {
    if crate::profile::is_foreign_id(id) {
        let message = format!("{id}: session not managed by mesa");
        return Err(Failure::new("not_found", message));
    }
    if let Some(found) = crate::profile::is_session_id(id)
        .then(|| crate::records::get(dir, id))
        .flatten()
    {
        return Ok(found);
    }
    let file = dir.join(format!("{id}.json"));
    if !crate::profile::is_session_id(id) || !file.exists() {
        return Err(Failure::new("not_found", format!("no session {id}")));
    }
    let shown = file.display().to_string();
    let reason = crate::records::reasons(dir)
        .unwrap_or_default()
        .into_iter()
        .find(|r| r.starts_with(&format!("{shown}:")));
    let reason = reason.unwrap_or_else(|| format!("{shown}: not valid JSON"));
    Err(Failure::new("invalid_config", reason))
}

/// store.ts `find(id)`: the record, none for no session, or `get`'s throw.
pub fn find(dir: &Path, id: &str) -> Result<Option<Record>, Failure> {
    match crate::records::find(dir, id) {
        Some(Ok(found)) => Ok(found),
        _ => record(dir, id).map(Some),
    }
}

/// registry.ts `readRegistry` (projects.rs `registry_read`), with what it throws for a file
/// that does not read here: readFileSync's error, else invalid_config.
pub fn registry(call: &Call) -> Result<Vec<Value>, Failure> {
    let file = PathBuf::from(crate::profile::path_of(call, "registry"));
    crate::projects::registry_read(&file).unwrap_or_else(|| Err(unread_registry(&file)))
}

fn unread_registry(file: &Path) -> Failure {
    match crate::state::read_text(file) {
        Err(failure) => failure,
        Ok(_) => Failure::new(
            "invalid_config",
            format!("{}: not valid YAML", file.display()),
        ),
    }
}

/// `findProject(name)` (projects.rs `registered`), a registry that does not read as core's throw.
pub fn registered(call: &Call, name: &str) -> Result<(), ExitCode> {
    crate::projects::registered(call, name).unwrap_or_else(|| {
        let file = PathBuf::from(crate::profile::path_of(call, "registry"));
        Err(unread_registry(&file).answer(call.json))
    })
}

/// `ctx.open()` then `findProject(name)` (projects.rs `opened`).
pub fn opened(call: &Call, name: &str) -> Result<(), ExitCode> {
    crate::config::loaded(call)?;
    registered(call, name)
}

/// The folder `project` is registered at; core's not_found when it is not.
pub fn project_path(call: &Call, project: &str) -> Result<String, Failure> {
    let entries = registry(call)?;
    let entry = entries.iter().find(|e| e["name"] == project);
    match entry {
        Some(e) => Ok(e["path"].as_str().unwrap_or_default().to_owned()),
        None => Err(Failure::new(
            "not_found",
            format!("no project named {project}; see mesa projects"),
        )),
    }
}

/// `sessionProjects`: its own project, then each additional one.
pub fn session_projects(r: &Record) -> Vec<String> {
    let own = r.get("project").and_then(Value::as_str).map(String::from);
    let more = r
        .get("additional")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    own.into_iter()
        .chain(more.filter_map(|a| a.get("project")?.as_str().map(String::from)))
        .collect()
}

/// `projectScope`: none for General.
pub fn project_scope(project: &str) -> Option<&str> {
    (project != crate::records::GENERAL_PROJECT).then_some(project)
}

/// `recordScope(ctx, given)`; `Err` is core's refusal as the answer.
pub fn of(
    call: &Call,
    project: Option<&str>,
    session: Option<&str>,
) -> Option<Result<Scope, ExitCode>> {
    Some(scope(call, project, session))
}

fn scope(call: &Call, project: Option<&str>, session: Option<&str>) -> Result<Scope, ExitCode> {
    let json = call.json;
    let actor = caller_found(call).map_err(|f| f.answer(json))?;
    let on = |r: Option<&Record>, p: Option<&str>| {
        r.zip(p)
            .is_some_and(|(r, p)| session_projects(r).iter().any(|x| x == p))
    };
    let session = match session.filter(|s| !s.is_empty()) {
        Some(id) => {
            if let Some(code) = crate::lookups::session(call, id) {
                return Err(code);
            }
            Some(record(&sessions(call), id).map_err(|f| f.answer(json))?)
        }
        None => on(actor.as_ref(), project).then(|| actor.clone()).flatten(),
    };
    let own = session
        .as_ref()
        .and_then(|s| s.get("project")?.as_str())
        .and_then(project_scope);
    let given = project;
    let project = project.or(own).map(String::from);
    if let Some(p) = project.as_deref().filter(|p| !p.is_empty()) {
        opened(call, p)?;
    }
    let given = given.filter(|p| !p.is_empty());
    if let (Some(s), Some(given)) = (&session, given)
        && !on(Some(s), Some(given))
    {
        let message = format!(
            "session {} is on {}, not {given}",
            id(Some(s)).unwrap_or_default(),
            session_projects(s).join(", ")
        );
        return Err(crate::output::usage_error(json, &message));
    }
    Ok(Scope {
        project: project.filter(|p| !p.is_empty()),
        session,
        actor,
    })
}

/// The folders a session's own files are in (session-writes.ts `ownFolders`): its folder or
/// worktree, else its project's, and each additional project's worktree; none in the home folder.
pub fn own_folders(call: &Call, s: &Record) -> Option<Result<Vec<String>, ExitCode>> {
    Some(folders_of(call, s))
}

fn folders_of(call: &Call, s: &Record) -> Result<Vec<String>, ExitCode> {
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(String::from);
    let mut folders = Vec::new();
    match text(s.get("cwd")).or_else(|| text(s.get("worktree").and_then(|w| w.get("path")))) {
        Some(folder) => folders.push(folder),
        None => {
            if let Some(project) = text(s.get("project")).as_deref().and_then(project_scope) {
                opened(call, project)?;
                let path = project_path(call, project).map_err(|f| f.answer(call.json))?;
                folders.push(path);
            }
        }
    }
    for a in s
        .get("additional")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        folders.extend(text(a.get("worktree").and_then(|w| w.get("path"))));
    }
    let home = std::env::home_dir().unwrap_or_default();
    let home = crate::opened::absolute(&home.to_string_lossy());
    Ok(folders
        .into_iter()
        .filter(|f| crate::opened::absolute(f) != home)
        .collect())
}
