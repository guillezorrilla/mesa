//! Recheck evidence for the rows a reader needs, or just the prerequisites of a dispatch.
//! The task lock never covers a scan of the whole history.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::tasks::{criteria, file};

pub(super) struct Snapshot {
    sessions: PathBuf,
    heads: HashMap<String, Option<String>>,
    digests: HashMap<String, Option<String>>,
}

impl Snapshot {
    pub(super) fn new(call: &Call) -> Self {
        Self {
            sessions: crate::profile::context::path_of(call, "sessions").into(),
            heads: HashMap::new(),
            digests: HashMap::new(),
        }
    }

    pub(super) fn head(&mut self, task: &Value) -> Option<String> {
        let worker = task["worker"].as_str()?;
        self.heads
            .entry(worker.to_owned())
            .or_insert_with(|| {
                let record = crate::sessions::record::store::get(&self.sessions, worker)?;
                clean_head(record.get("worktree")?["path"].as_str()?)
            })
            .clone()
    }

    pub(super) fn digest(&mut self, path: &str) -> Option<String> {
        self.digests
            .entry(path.to_owned())
            .or_insert_with(|| {
                const MAX: u64 = 8 * 1024 * 1024;
                // The authorized canonical path must still resolve to itself on each read.
                if std::fs::canonicalize(path).ok()?.to_str()? != path {
                    return None;
                }
                let file = std::fs::File::options()
                    .read(true)
                    .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
                    .open(path)
                    .ok()?;
                let meta = file.metadata().ok()?;
                if !meta.is_file() || meta.len() > MAX {
                    return None;
                }
                let mut bytes = Vec::new();
                file.take(MAX + 1).read_to_end(&mut bytes).ok()?;
                (1..=MAX)
                    .contains(&(bytes.len() as u64))
                    .then(|| crate::shared::hash::sha256(&bytes))
            })
            .clone()
    }

    fn refresh(&mut self, task: &mut Value, required_only: bool) {
        let Some(rows) = task["criteria"].as_array() else {
            return;
        };
        let current = rows
            .iter()
            .any(|r| (!required_only || r["required"] == true) && r.get("evidence").is_some())
            .then(|| self.head(task))
            .flatten();
        for row in task["criteria"].as_array_mut().into_iter().flatten() {
            if required_only && row["required"] != true {
                continue;
            }
            let e = &row["evidence"];
            row["status"] = if e.is_null() {
                json!("unchecked")
            } else if current.as_deref() != e["revision"].as_str()
                || e["source"]
                    .as_str()
                    .and_then(|path| self.digest(path))
                    .as_deref()
                    != e["digest"].as_str()
            {
                json!("stale")
            } else {
                e["result"].clone()
            };
        }
    }
}

// A caller in a Git hook may have an entirely different index, work tree and HEAD.
fn clean_head(path: &str) -> Option<String> {
    if !Path::new(path).join(".git").exists() {
        return None;
    }
    let args = [
        "-C",
        path,
        "--no-optional-locks",
        "status",
        "--porcelain=v2",
        "--branch",
        "--untracked-files=normal",
        "--ignore-submodules=none",
    ];
    let mut git = std::process::Command::new("git");
    for key in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_NAMESPACE",
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_PARAMETERS",
    ] {
        git.env_remove(key);
    }
    let (true, bytes) = crate::shared::process::bytes_of(git.args(args), 1, None, 1024 * 1024)??
    else {
        return None;
    };
    let mut lines = std::str::from_utf8(&bytes).ok()?.lines();
    let head = lines.next()?.strip_prefix("# branch.oid ")?;
    (matches!(head.len(), 40 | 64) && lines.all(|line| line.starts_with("# ")))
        .then(|| head.to_owned())
}

fn deps(tasks: &[Value], wanted: impl Fn(&Value) -> bool) -> HashSet<String> {
    tasks
        .iter()
        .filter(|t| wanted(t))
        .flat_map(|t| t["deps"].as_array().into_iter().flatten())
        .filter_map(|d| d.as_str().map(str::to_owned))
        .collect()
}

/// Do Git and file reads before taking the task lock. A result belongs only to
/// the worker and evidence we saw. Refuse a changed prerequisite rather than using old checks.
pub(super) fn before_change<'a>(
    call: &'a Call,
    path: &'a Path,
) -> (
    bool,
    impl FnOnce(Option<&Value>) -> Result<file::TasksAndGates, crate::cli::output::Failure> + 'a,
) {
    let checked = super::commands::peek(path)
        .and_then(|(tasks, _)| file::settle(call, tasks))
        .map(|tasks| {
            let needed = match call.name.as_str() {
                "tasks create" => super::create::comma_list(call.flag("deps"))
                    .into_iter()
                    .collect(),
                "tasks retry" => deps(&tasks, |t| t["id"] == call.arg("id")),
                "worker" => deps(&tasks, |t| t["id"] == call.flag("task")),
                _ => HashSet::new(),
            };
            let mut snapshot = Snapshot::new(call);
            let mut checked = HashMap::new();
            for mut t in tasks {
                let id = t["id"].as_str().unwrap_or_default().to_owned();
                if !needed.contains(&id) {
                    continue;
                }
                let required: Vec<_> = t["criteria"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .filter(|(_, row)| row["required"] == true)
                    .map(|(i, row)| (i, row.clone()))
                    .collect();
                if !required.is_empty() {
                    snapshot.refresh(&mut t, true);
                    checked.insert(id, (t, required));
                }
            }
            checked
        });
    let verified = checked.as_ref().is_ok_and(|rows| !rows.is_empty());
    (verified, move |current| {
        let (mut tasks, gates) = file::settled_file(call, path, current)?;
        let checked = checked?;
        if checked.is_empty() {
            return Ok((tasks, gates));
        }
        for t in &mut tasks {
            let Some((verified, required)) = checked.get(t["id"].as_str().unwrap_or_default())
            else {
                continue;
            };
            for (i, row) in required {
                if verified["worker"] != t["worker"] || row != &t["criteria"][*i] {
                    return Err(crate::cli::output::Failure::new(
                        "locked",
                        "prerequisite checks changed, try again",
                    ));
                }
                t["criteria"][*i]["status"] = verified["criteria"][*i]["status"].clone();
            }
        }
        Ok((file::with_states(tasks), gates))
    })
}

pub(super) fn for_ready(
    call: &Call,
    tasks: Vec<Value>,
    selected: impl Fn(&Value) -> bool,
) -> Vec<Value> {
    let needed = deps(&tasks, |t| file::is_open(t) && selected(t));
    prerequisites(call, tasks, needed)
}

fn prerequisites(call: &Call, mut tasks: Vec<Value>, needed: HashSet<String>) -> Vec<Value> {
    if needed.is_empty() {
        return tasks;
    }
    let mut snapshot = Snapshot::new(call);
    for task in &mut tasks {
        if needed.contains(task["id"].as_str().unwrap_or_default()) {
            snapshot.refresh(task, true);
        }
    }
    file::with_states(tasks)
}

/// Outside the lock, refresh visible rows plus any prerequisites in another graph.
pub(super) fn for_display(
    call: &Call,
    mut tasks: Vec<Value>,
    visible: impl Fn(&Value) -> bool,
) -> Vec<Value> {
    let needed = deps(&tasks, &visible);
    let mut snapshot = Snapshot::new(call);
    for task in &mut tasks {
        let shown = visible(task);
        if shown || needed.contains(task["id"].as_str().unwrap_or_default()) {
            snapshot.refresh(task, !shown);
            if task["state"] == "succeeded" && !criteria::releases(task) {
                task["checksPending"] = json!(true);
            }
        }
    }
    file::with_states(tasks)
}
