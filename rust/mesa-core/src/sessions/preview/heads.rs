//! One repository at a time, including a session's additional worktrees.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};

use crate::cli::{dispatch::Call, output::Failure};
use crate::git::command::{Look, commit, current_branch, resolve_checkout};
use crate::sessions::{
    board::successors,
    record::{holders, store},
};

#[derive(Serialize)]
pub(super) struct Head {
    pub id: String,
    pub path: String,
    pub branch: String,
    pub oid: String,
    skipped: Vec<String>,
}

pub(super) fn revisions(project: &str, heads: &[Head]) -> String {
    // A branch switch or another checkout at the same commit also changes the selection.
    let selection: Vec<_> = heads
        .iter()
        .map(|h| (&h.id, &h.path, &h.branch, &h.oid))
        .collect();
    crate::shared::hash::sha256(json!([project, selection]).to_string().as_bytes())
}

fn read(
    dir: &Path,
    registry: &[Value],
    project: &str,
    record: &Value,
    parent: bool,
) -> Result<Head, Failure> {
    let id = record["id"].as_str().unwrap_or_default();
    let folder = if record["project"] == project {
        let (_, _, cwd) = crate::sessions::merge::working_folder(dir, id)
            .ok_or_else(|| Failure::internal(format!("cannot read checkout of {id}")))??;
        cwd.map(crate::sessions::diff::checkout_root)
    } else {
        let held = holders::held(record)
            .into_iter()
            .find(|(name, _)| name == project);
        if held.is_none() && !parent {
            return Err(Failure::usage(format!("{id} does not work in {project}")));
        }
        // For a coordinator outside this repository the target is its registered checkout.
        held.and_then(|(_, tree)| tree["path"].as_str().map(str::to_owned))
    };
    let path = resolve_checkout(registry, project, folder.as_deref())?;
    let branch =
        current_branch(&path)?.ok_or_else(|| Failure::usage(format!("{path} is on no branch")))?;
    let oid = commit(&path, "HEAD")?;
    Ok(Head {
        id: id.to_owned(),
        path,
        branch,
        oid,
        skipped: Vec::new(),
    })
}

pub(super) fn inspect(heads: &mut [Head], cancelled: &dyn Fn() -> bool) -> Result<(), Failure> {
    for head in heads {
        let status = super::git(
            &head.path,
            &[
                "--no-optional-locks",
                "status",
                "--porcelain=v1",
                "-z",
                "--no-renames",
                "--untracked-files=all",
            ],
            15,
            cancelled,
        )?;
        if !status.ok {
            return Err(Failure::usage(format!(
                "cannot list excluded edits: {}",
                status.detail().unwrap_or_default()
            )));
        }
        head.skipped = status
            .stdout
            .split_terminator('\0')
            .filter_map(|line| line.get(3..))
            .map(str::to_owned)
            .collect();
    }
    Ok(())
}

pub(super) fn selected(
    call: &Call,
    registry: &[Value],
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<Head>, Failure> {
    let parent = call.arg("parent");
    let project = call.arg("project");
    let dir = crate::profile::context::path_of(call, "sessions");
    let records: Vec<_> = store::readable(Path::new(&dir))
        .ok_or_else(|| Failure::internal("cannot list sessions"))?
        .into_iter()
        .map(Value::Object)
        .collect();
    let parents = successors::parents_now(&records);
    let holders = holders::worktree_holders(&records);
    let mut heads = Vec::new();
    for id in std::iter::once(parent).chain(call.rest("workers").iter().map(String::as_str)) {
        super::running(cancelled)?;
        let target = heads.is_empty();
        if !target
            && !parents
                .iter()
                .any(|(child, p)| child == id && p.as_deref() == Some(parent))
        {
            return Err(Failure::usage(format!("{id} is not a worker of {parent}")));
        }
        let record = records
            .iter()
            .find(|r| r["id"] == id)
            .ok_or_else(|| Failure::new("not_found", format!("no session {id}")))?;
        if record["pending"].is_object()
            || record["lastState"]["state"] == "queued"
            || (!target && record["kind"] != "interactive")
        {
            return Err(Failure::usage(format!(
                "{id} has no agent checkout to preview"
            )));
        }
        if let Some(taken) = holders::taken_over(record, &holders)
            .iter()
            .find(|t| t["project"] == project)
        {
            return Err(Failure::usage(format!(
                "{} took over the {project} worktree of {id}",
                taken["holder"].as_str().unwrap_or_default()
            )));
        }
        let head = read(Path::new(&dir), registry, project, record, target)?;
        if heads.iter().any(|h: &Head| h.path == head.path) {
            return Err(Failure::usage(format!("{id} shares a selected checkout")));
        }
        heads.push(head);
    }
    Ok(heads)
}

/// A path in two diffs is only a warning. Keep both sides of renames and dirty files.
pub(super) fn overlaps(
    heads: &[Head],
    cancelled: &dyn Fn() -> bool,
) -> Result<Option<Vec<Value>>, Failure> {
    let mut by_path: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for head in &heads[1..] {
        let look = Look::default();
        let args = look.args(&[
            "--name-only",
            "-z",
            "--no-renames",
            "--merge-base",
            &heads[0].oid,
            &head.oid,
        ]);
        // A slow comparison or several best bases need not prevent the merge.
        let diff = match super::git(&head.path, &args, 30, cancelled) {
            Ok(diff) if diff.ok => diff,
            _ => {
                super::running(cancelled)?;
                return Ok(None);
            }
        };
        let paths: BTreeSet<_> = diff
            .stdout
            .split_terminator('\0')
            .chain(head.skipped.iter().map(String::as_str))
            .collect();
        for path in paths {
            by_path.entry(path.to_owned()).or_default().push(&head.id);
        }
    }
    Ok(Some(
        by_path
            .into_iter()
            .filter(|(_, ids)| ids.len() > 1)
            .map(|(path, workers)| json!({"path":path,"workers":workers}))
            .collect(),
    ))
}
