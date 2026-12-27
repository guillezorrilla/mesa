//! Recheck evidence for the rows a reader needs, or just the prerequisites of a dispatch.
//! The task lock never covers a scan of the whole history.

use std::collections::{HashMap, HashSet};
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
                let meta = std::fs::metadata(path).ok()?;
                if !meta.is_file() || meta.len() == 0 || meta.len() > 8 * 1024 * 1024 {
                    return None;
                }
                Some(crate::shared::hash::sha256(&std::fs::read(path).ok()?))
            })
            .clone()
    }

    fn refresh(&mut self, task: &mut Value) {
        let Some(rows) = task["criteria"].as_array() else {
            return;
        };
        let current = rows
            .iter()
            .any(|r| r.get("evidence").is_some())
            .then(|| self.head(task))
            .flatten();
        for row in task["criteria"].as_array_mut().into_iter().flatten() {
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
    let (true, bytes) = crate::shared::process::run_bytes_bare("git", &args, 1, None)?? else {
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

pub(super) fn for_dispatch(call: &Call, mut tasks: Vec<Value>) -> Vec<Value> {
    let needed = match call.name.as_str() {
        "tasks create" => super::create::comma_list(call.flag("deps"))
            .into_iter()
            .collect(),
        "tasks retry" => deps(&tasks, |t| t["id"] == call.arg("id")),
        "worker" if call.values.given("task") => deps(&tasks, |t| t["id"] == call.flag("task")),
        "worker" if call.values.given("ready") => deps(&tasks, file::is_open),
        _ => return tasks,
    };
    if needed.is_empty() {
        return tasks;
    }
    let mut snapshot = Snapshot::new(call);
    for task in &mut tasks {
        if needed.contains(task["id"].as_str().unwrap_or_default()) {
            snapshot.refresh(task);
        }
    }
    file::with_states(tasks)
}

/// Outside the lock, refresh visible rows plus any prerequisites in another graph.
pub(super) fn for_display(call: &Call, mut tasks: Vec<Value>, id: Option<&str>) -> Vec<Value> {
    let visible = |t: &Value| match id {
        Some(id) => t["id"] == id,
        None => {
            call.values.value("graph").is_none_or(|g| t["graph"] == g)
                && call
                    .values
                    .value("coordinator")
                    .is_none_or(|c| t["coordinator"] == c)
        }
    };
    let needed = deps(&tasks, visible);
    let mut snapshot = Snapshot::new(call);
    for task in &mut tasks {
        if visible(task) || needed.contains(task["id"].as_str().unwrap_or_default()) {
            snapshot.refresh(task);
            if task["state"] == "succeeded" && !criteria::releases(task) {
                task["checksPending"] = json!(true);
            }
        }
    }
    file::with_states(tasks)
}
