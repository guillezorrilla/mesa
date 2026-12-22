//! Where a share can continue on this Mac (ADR-0041): the projects here that are its own, by the
//! repository's address first, and the files that are not here without one.

use std::path::Path;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::Failure;
use crate::impact::report::counted;
use crate::sessions::record::store::{GENERAL_PROJECT, project_label};
use crate::shared::untrusted::short;

const NAMED: usize = 5;

/// What a person is told of the shared project, its words another person's.
pub(super) struct Theirs {
    pub name: String,
    pub repository: Option<String>,
    /// The projects here that are the shared one; `GENERAL_PROJECT` for a share of a General session.
    pub matches: Vec<String>,
    /// The files its diff names.
    pub files: Vec<String>,
}

pub(super) fn theirs(call: &Call, bundle: &Value) -> Result<Theirs, Failure> {
    let project = bundle["project"].as_str().unwrap_or_default();
    let repository = bundle["repository"].as_str();
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(Path::new(&registry))?;
    let here = registry.iter().filter_map(|entry| {
        let path = entry["path"].as_str().filter(|p| Path::new(p).is_dir())?;
        Some((entry["name"].as_str()?, path))
    });
    let mut matches: Vec<String> = match repository {
        Some(address) => here
            .filter(|(_, path)| {
                crate::git::remote::address(path)
                    .is_some_and(|own| own.eq_ignore_ascii_case(address))
            })
            .map(|(name, _)| name.to_owned())
            .collect(),
        None => here
            .filter(|(name, _)| *name == project)
            .map(|(name, _)| name.to_owned())
            .collect(),
    };
    // Of two checkouts of one repository, the one with the share's name first.
    matches.sort_by_key(|name| name != project);
    let general = project == project_label(GENERAL_PROJECT);
    if general && matches.is_empty() && repository.is_none() && bundle["diff"].is_null() {
        matches.push(GENERAL_PROJECT.to_owned());
    }
    let files = bundle["diff"]["files"].as_array().into_iter().flatten();
    Ok(Theirs {
        name: short(project, 80).unwrap_or_else(|| "an unnamed project".to_owned()),
        repository: repository.map(str::to_owned),
        matches,
        files: files
            .filter_map(|f| short(f["path"].as_str()?, 200))
            .collect(),
    })
}

impl Theirs {
    /// `its 7 changed files (a.rs, b.rs and 5 more) are`
    fn missing(&self) -> String {
        let named = self.files.iter().take(NAMED).cloned().collect::<Vec<_>>();
        let named = named.join(", ");
        match self.files.len() {
            0 => "its files are".to_owned(),
            1 => format!("its 1 changed file ({named}) is"),
            n if n > NAMED => format!(
                "its {} ({named} and {} more) are",
                counted(n, "changed file"),
                n - NAMED
            ),
            n => format!("its {} ({named}) are", counted(n, "changed file")),
        }
    }

    /// Why continuing on `project` (none chosen: on this Mac at all) is without the code.
    pub(super) fn warning(&self, project: Option<&str>) -> String {
        let at = self.repository.as_ref();
        let at = at.map_or(String::new(), |address| format!(" ({address})"));
        let name = &self.name;
        let start = match (project, self.matches.first()) {
            (Some(project), Some(own)) => format!(
                "This share is of a session on {name}{at}, which is {} here, not {}.",
                project_label(own),
                project_label(project)
            ),
            _ => format!("This Mac does not have {name}{at}, the project this share is of."),
        };
        format!(
            "{start} Its conversation and changes can be read, but {} not there, so the agent cannot open, run or change them.",
            self.missing()
        )
    }

    /// What a person can do when none of their projects is the shared one.
    pub(super) fn choices(&self) -> String {
        let get = self.repository.as_ref().map_or(String::new(), |address| {
            format!("get it first with mesa projects clone https://{address}, or ")
        });
        format!(
            "To go on, {get}continue without the code with --general --yes, or name a project of yours and --yes"
        )
    }

    /// The same for `--json`, for a start on `project`.
    pub(super) fn data(&self, project: Option<&str>) -> Value {
        let matched = project.is_some_and(|p| self.is(p));
        json!({
            "shared": self.name,
            "repository": self.repository,
            "matched": matched,
            "matches": self.matches,
            "project": project,
            "missing": if matched { &[][..] } else { &self.files[..] },
        })
    }

    pub(super) fn is(&self, project: &str) -> bool {
        self.matches.iter().any(|name| name == project)
    }
}

/// The files of `patch` that are different in `project`, as a new worktree of it starts; `Err` when the
/// patch may not go in at all.
/// shortcut: before that worktree's fetch, so newer commits on origin can still refuse the patch.
pub(super) fn misfits(call: &Call, project: &str, patch: &str) -> Result<Vec<String>, String> {
    let config = crate::profile::config::opened(call).map_err(|f| f.message)?;
    let start = crate::worktrees::create::start_of(call, &config, project);
    let (repo, commit) = start.map_err(|f| f.message)?;
    let files = crate::worktrees::patch::misfits(&repo, &commit, patch)?;
    Ok(files.iter().filter_map(|f| short(f, 200)).collect())
}

/// What `mesa share read --summary` adds for this Mac: the projects here that are the shared one, and
/// whether the changes fit the first of them.
pub(super) fn summary(call: &Call, bundle: &Value) -> Result<Value, Failure> {
    let theirs = theirs(call, bundle)?;
    let patch = bundle["diff"]["patch"].as_str().unwrap_or_default();
    let first = theirs.matches.first().filter(|_| !patch.is_empty());
    let fits = first.map(|project| misfits(call, project, patch));
    let (misfits, unfit) = match fits {
        Some(Ok(files)) => (files, None),
        Some(Err(why)) => (Vec::new(), short(&why, 300)),
        None => (Vec::new(), None),
    };
    Ok(
        json!({"repository": theirs.repository, "matches": theirs.matches, "misfits": misfits, "unfit": unfit}),
    )
}
