//! `mesa merge` (sessions/service/merge.ts `merge` over git/merge.ts `mergeBranch`): a worker's
//! branch merged into the checkout of the session it reports to with `git merge --no-ff`, or
//! the conflict aborted and named; a merge receipt either way.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Map, Value, json};

use crate::cli::dispatch::Call;
use crate::git::command::{command, must};
use crate::sessions::window::tmux::Failed;

fn usage(message: String) -> Failed {
    Failed::new("usage", message)
}

/// A session read for a merge: its record, its project, and the folder its agent works in.
type Working = (Value, String, Option<String>);

/// readings.ts `workingFolder`: the record with its readings refreshed, its project and the
/// folder its agent works in; `None` when the record or its readings do not read here.
pub fn working_folder(dir: &Path, id: &str) -> Option<Result<Working, Failed>> {
    let path = dir.join(format!("{id}.json"));
    if !crate::profile::context::is_session_id(id) || !path.exists() {
        return Some(Err(Failed::new("not_found", format!("no session {id}"))));
    }
    let mut r = match crate::sessions::record::store::record(dir, id) {
        Ok(r) => Value::Object(r),
        Err(failure) => return Some(Err(failure.into())),
    };
    let patch = crate::sessions::board::readings::changes(&r)?;
    if !patch.is_empty() {
        // refreshReadings: a record it cannot write keeps its last reading.
        if let Some(Ok(written)) = crate::sessions::record::store::update(dir, id, |_| patch) {
            r = Value::Object(written);
        }
    }
    // The record schema requires a project.
    let project = r["project"].as_str().unwrap_or_default().to_owned();
    if project == crate::sessions::record::store::GENERAL_PROJECT {
        return Some(Err(usage(
            "a General session has no project checkout".into(),
        )));
    }
    let folder = r["cwd"]
        .as_str()
        .or(r["worktree"]["path"].as_str())
        .map(str::to_owned);
    Some(Ok((r, project, folder)))
}

/// The checkout at `cwd`'s uncommitted changes, untracked files too with `untracked`.
fn changes(cwd: &str, untracked: bool) -> Result<bool, Failed> {
    let files = format!("--untracked-files={}", if untracked { "all" } else { "no" });
    let why = format!("cannot read the checkout at {cwd}");
    Ok(!must(cwd, &["status", "--porcelain=v1", "-z", &files], &why, 10)?.is_empty())
}

/// `mergeBranch`: `branch`, checked out at `from`, merged into the checkout at `into`; its new
/// head, or the conflicting files once the merge is aborted.
fn merge_branch(into: &str, from: &str, branch: &str) -> Result<Map<String, Value>, Failed> {
    if crate::git::command::current_branch(into)?.is_none() {
        return Err(usage(format!(
            "the checkout it merges into is on no branch ({into})"
        )));
    }
    if let Some(op) = crate::git::command::operation_in(into)? {
        return Err(usage(format!(
            "a {op} is under way in the checkout it merges into: finish or abort it first ({into})"
        )));
    }
    if changes(into, false)? {
        return Err(usage(format!(
            "the checkout it merges into has uncommitted changes: commit them first ({into})"
        )));
    }
    if changes(from, true)? {
        return Err(usage(format!(
            "the worker's checkout has uncommitted changes: commit them first ({from})"
        )));
    }
    let merged = merge_head(into, branch, &[])?;
    let detail = merged.detail().unwrap_or_default().to_owned();
    let mut out = Map::new();
    if merged.ok {
        let head = must(into, &["rev-parse", "HEAD"], "cannot read the merge", 60)?;
        out.insert("merged".into(), json!(true));
        out.insert(
            "head".into(),
            json!(crate::shared::formats::schema::js_trim(&head)),
        );
        return Ok(out);
    }
    // Nothing under way before it, so a merge under way now is this one's.
    if crate::git::command::operation_in(into)?.is_none() {
        return Err(usage(format!("cannot merge {branch}: {detail}")));
    }
    let conflicts = conflict_paths(into)?;
    let why = format!("cannot abort the merge of {branch} in {into}");
    must(into, &["merge", "--abort"], &why, 60)?;
    if conflicts.is_empty() {
        return Err(usage(format!(
            "cannot merge {branch}, the merge was aborted: {detail}"
        )));
    }
    out.insert("merged".into(), json!(false));
    out.insert("conflicts".into(), json!(conflicts));
    Ok(out)
}

pub(super) fn merge_head(
    into: &str,
    head: &str,
    config: &[&str],
) -> Result<crate::shared::process::Ran, Failed> {
    let args = [config, &["merge", "--no-ff", "--no-edit", head]].concat();
    command(into, &args, 120)
}

pub(super) fn conflict_paths(into: &str) -> Result<Vec<String>, Failed> {
    let unmerged = command(into, &["diff", "--name-only", "-z", "--diff-filter=U"], 5)?;
    Ok(if unmerged.ok {
        unmerged
            .stdout
            .split_terminator('\0')
            .map(str::to_owned)
            .collect()
    } else {
        Vec::new()
    })
}

/// The merge itself, past the receipt's settled parts: its result, or the error to print.
fn merge(
    call: &Call,
    dir: &Path,
    child: &str,
    worker: &Value,
) -> Option<Result<Map<String, Value>, Result<Failed, ExitCode>>> {
    let target = match call.values.value("into") {
        Some(into) => Some(into.to_owned()),
        None => {
            let records: Vec<Value> = crate::sessions::record::store::readable(dir)?
                .into_iter()
                .map(Value::Object)
                .collect();
            worker["id"]
                .as_str()
                .and_then(|id| crate::sessions::board::successors::parent_now(&records, id))
        }
    };
    let Some(target) = target.filter(|t| !t.is_empty()) else {
        let message = format!("session {child} has no parent to merge into; name one with --into");
        return Some(Err(Ok(usage(message))));
    };
    let (found, from_project, from_folder) = match working_folder(dir, child)? {
        Ok(read) => read,
        Err(f) => return Some(Err(Ok(f))),
    };
    let (_, to_project, to_folder) = match working_folder(dir, &target)? {
        Ok(read) => read,
        Err(f) => return Some(Err(Ok(f))),
    };
    if crate::sessions::input::send::waiting(&found) || found["lastState"]["state"] == "working" {
        let state = found["lastState"]["state"].as_str().unwrap_or_default();
        let message =
            format!("session {child} is still in its turn ({state}); merge it once its turn ends");
        return Some(Err(Ok(usage(message))));
    }
    if from_project != to_project {
        let message = format!(
            "session {child} works in {from_project} and {target} in {to_project}; merge within one project"
        );
        return Some(Err(Ok(usage(message))));
    }
    if let Err(code) = crate::profile::config::loaded(call) {
        return Some(Err(Err(code)));
    }
    let registry = match crate::receipts::record_scope::registry(call) {
        Ok(registry) => registry,
        Err(failure) => return Some(Err(Ok(failure.into()))),
    };
    let run = || -> Result<Map<String, Value>, Failed> {
        let source = crate::git::command::resolve_checkout(
            &registry,
            &from_project,
            from_folder.as_deref(),
        )?;
        let dest =
            crate::git::command::resolve_checkout(&registry, &to_project, to_folder.as_deref())?;
        if source == dest {
            return Err(usage(format!(
                "sessions {child} and {target} share one checkout; there is nothing to merge"
            )));
        }
        let Some(branch) = crate::git::command::current_branch(&source)? else {
            return Err(usage(format!("session {child}'s checkout is on no branch")));
        };
        let mut merged = merge_branch(&dest, &source, &branch)?;
        merged.insert("child".into(), json!(child));
        merged.insert("into".into(), json!(target));
        merged.insert("branch".into(), json!(branch));
        merged.insert("checkout".into(), json!(dest));
        Ok(merged)
    };
    Some(run().map_err(Ok))
}

pub fn answer(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let child = call.arg("child");
    let dir = crate::profile::context::path_of(call, "sessions");
    let dir = Path::new(&dir);
    let worker = match crate::sessions::record::store::record(dir, child) {
        Ok(worker) => Value::Object(worker),
        Err(failure) => return Some(failure.answer(json)),
    };
    // What the receipt needs is settled before anything is written.
    let vault = crate::receipts::write::vault_for(call)?;
    let profile = crate::profile::context::current(call);
    // The front door read the arguments as UTF-8 to make this call.
    let argv = crate::cli::dispatch::argv().unwrap_or_default();
    let mut r = match merge(call, dir, child, &worker)? {
        Ok(r) => r,
        Err(Ok(failed)) => return Some(failed.print(json)),
        Err(Err(code)) => return Some(code),
    };
    let s = |k: &str| r[k].as_str().unwrap_or_default().to_owned();
    let (into, branch) = (s("into"), s("branch"));
    let merged = r["merged"] == true;
    let conflicts: Vec<String> = r
        .get("conflicts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_str().map(str::to_owned))
        .collect();
    let mut inputs = Map::new();
    inputs.insert("child".into(), json!(child));
    if let Some(i) = call.values.value("into").filter(|i| !i.is_empty()) {
        inputs.insert("into".into(), json!(i));
    }
    let mut outputs = json!({"into": into, "branch": branch, "merged": merged});
    if merged {
        outputs["head"] = r["head"].clone();
    } else {
        outputs["conflicts"] = r["conflicts"].clone();
    }
    let summary = if merged {
        format!("Merged {branch} from {child} into {into}")
    } else {
        format!(
            "Merge of {branch} from {child} into {into} stopped on {} conflicting files",
            conflicts.len()
        )
    };
    let agent = worker["agent"]
        .as_str()
        .filter(|a| *a != "terminal")
        .map(str::to_owned);
    let action = crate::receipts::write::Action {
        kind_type: "session",
        kind: "merge",
        summary,
        project: worker["project"].as_str().map(str::to_owned),
        session: Some(child.to_owned()),
        agent,
        inputs: Value::Object(inputs),
        outputs,
        ..Default::default()
    };
    let (receipt, warning) = crate::receipts::write::kept(vault, &profile, &argv, action);
    let mut text = if merged {
        format!("merged {branch} into {into} ({})", s("checkout"))
    } else {
        format!(
            "not merged: {branch} conflicts with {into} in {}; the merge was aborted",
            conflicts.join(", ")
        )
    };
    r.insert("receipt".into(), receipt);
    if let Some(w) = warning {
        text.push_str(&format!("\nwarning: {w}"));
        r.insert("warning".into(), json!(w));
    }
    let code = crate::cli::output::say_data(json, &Value::Object(r), &text);
    Some(if merged { code } else { ExitCode::from(1) })
}
