//! receipts/record-scope.ts `recordScope`: whom a kept record belongs to, the project and
//! session given, the session defaulting to the Caller when it is on that project, and the
//! Caller as the actor.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Map, Value};

use crate::dispatch::Call;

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
fn sessions(call: &Call) -> Option<PathBuf> {
    Some(PathBuf::from(crate::profile::path_of(call, "sessions")))
}

/// `callerOf(...).session`: this profile's session whose window this runs in.
pub fn caller(call: &Call) -> Option<Option<Record>> {
    let profile = crate::profile::current(call);
    Some(crate::records::caller(&profile, &sessions(call)?)?.0)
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
    let actor = caller(call)?;
    let on = |r: Option<&Record>, p: Option<&str>| {
        r.zip(p)
            .is_some_and(|(r, p)| session_projects(r).iter().any(|x| x == p))
    };
    let session = match session.filter(|s| !s.is_empty()) {
        Some(id) => {
            if let Some(code) = crate::lookups::session(call, id) {
                return Some(Err(code));
            }
            Some(crate::records::get(&sessions(call)?, id)?)
        }
        None => on(actor.as_ref(), project).then(|| actor.clone()).flatten(),
    };
    let own = session
        .as_ref()
        .and_then(|s| s.get("project")?.as_str())
        .and_then(project_scope);
    let given = project;
    let project = project.or(own).map(String::from);
    if let Some(p) = project.as_deref().filter(|p| !p.is_empty())
        && let Err(code) = crate::projects::opened(call, p)?
    {
        return Some(Err(code));
    }
    let given = given.filter(|p| !p.is_empty());
    if let (Some(s), Some(given)) = (&session, given)
        && !on(Some(s), Some(given))
    {
        let message = format!(
            "session {} is on {}, not {given}",
            id(Some(s))?,
            session_projects(s).join(", ")
        );
        return Some(Err(crate::output::usage_error(call.json, &message)));
    }
    Some(Ok(Scope {
        project: project.filter(|p| !p.is_empty()),
        session,
        actor,
    }))
}

/// The folders a session's own files are in (session-writes.ts `ownFolders`): its folder or
/// worktree, else its project's, and each additional project's worktree; none in the home folder.
pub fn own_folders(call: &Call, s: &Record) -> Option<Result<Vec<String>, ExitCode>> {
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(String::from);
    let mut folders = Vec::new();
    match text(s.get("cwd")).or_else(|| text(s.get("worktree").and_then(|w| w.get("path")))) {
        Some(folder) => folders.push(folder),
        None => {
            if let Some(project) = text(s.get("project")).as_deref().and_then(project_scope) {
                if let Err(code) = crate::projects::opened(call, project)? {
                    return Some(Err(code));
                }
                let registry = crate::profile::path_of(call, "registry");
                let entries = crate::projects::registry(Path::new(&registry))?;
                let entry = entries.iter().find(|e| e["name"] == project)?;
                folders.push(entry["path"].as_str()?.to_owned());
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
    let home = crate::opened::absolute(&std::env::var("HOME").ok()?)?;
    Some(Ok(folders
        .into_iter()
        .filter(|f| crate::opened::absolute(f).is_none_or(|f| f != home))
        .collect()))
}
