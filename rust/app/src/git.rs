//! Git as core runs it (git/command.ts `gitCommand` through lib/process.ts's runner): `git -C
//! <cwd> ...` in this process's environment, stdin closed, five seconds at most. A missing git,
//! a timeout or output that is not UTF-8 is `None`, for the original to report.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// `gitCommand`: `Some(Ok(stdout))`, `Some(Err(()))` when git ran and failed.
pub fn git(cwd: &str, args: &[&str]) -> Option<Result<String, ()>> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let start = Instant::now();
    // Output past the pipe's buffer would stall the wait: read it on its own thread.
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut stdout, &mut out).map(|_| out)
    });
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            return None;
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    let out = String::from_utf8(reader.join().ok()?.ok()?).ok()?;
    Some(if status.success() { Ok(out) } else { Err(()) })
}

/// `realpathSync.native`, as UTF-8.
fn real(path: &str) -> Option<String> {
    std::fs::canonicalize(path)
        .ok()?
        .into_os_string()
        .into_string()
        .ok()
}

/// `resolveCheckout` for a project's registered root (no `--checkout`): `Err` with core's
/// message and code, `None` for the original.
pub fn root_checkout(
    registry: &[Value],
    project: &str,
) -> Option<Result<Value, (&'static str, String)>> {
    let Some(entry) = registry.iter().find(|e| e["name"] == project) else {
        return Some(Err((
            "not_found",
            format!("no project named {project}; see mesa projects"),
        )));
    };
    let Some(root) = real(entry["path"].as_str()?) else {
        return Some(Err((
            "not_found",
            format!("checkout {} is unavailable", entry["path"].as_str()?),
        )));
    };
    // A failed rev-parse, or one naming another folder, is the original's usage error.
    let top = git(&root, &["rev-parse", "--show-toplevel"])?.ok()?;
    if real(crate::schema::js_trim(&top))? != root {
        return None;
    }
    let listed = git(&root, &["worktree", "list", "--porcelain", "-z"])?.ok()?;
    let listed = listed
        .split('\0')
        .filter_map(|f| f.strip_prefix("worktree "))
        .filter_map(|p| std::fs::canonicalize(p).ok());
    if !listed.into_iter().any(|p| p == Path::new(&root)) {
        return None;
    }
    Some(Ok(
        json!({"project": project, "path": root, "registered": true}),
    ))
}

const UNMERGED: [&str; 7] = ["DD", "AU", "UD", "UA", "DU", "AA", "UU"];

/// `changesOf`: `git status --porcelain=v1 -z` as changes.
fn changes(output: &str) -> Vec<Value> {
    let fields: Vec<&str> = output.split('\0').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < fields.len() {
        let field = fields[i];
        i += 1;
        if field.is_empty() {
            continue;
        }
        let mut chars = field.chars();
        let index = chars.next().unwrap_or(' ').to_string();
        let tree = chars.next().unwrap_or(' ').to_string();
        let path: String = field.chars().skip(3).collect();
        let mut change = json!({"path": path, "index": index, "workingTree": tree});
        if ["R", "C"].contains(&index.as_str()) || ["R", "C"].contains(&tree.as_str()) {
            change["oldPath"] = fields.get(i).map_or(Value::Null, |p| json!(p));
            i += 1;
            if change["oldPath"].is_null() {
                change.as_object_mut().map(|c| c.remove("oldPath"));
            }
        }
        if UNMERGED.contains(&format!("{index}{tree}").as_str()) {
            change["conflicted"] = json!(true);
        }
        out.push(change);
    }
    out
}

/// `readGitStatus` of a checkout; a pre-commit hook file, whose run permission core reads with
/// `access`, is `None`.
pub fn status(checkout: Value) -> Option<Value> {
    let path = checkout["path"].as_str()?.to_owned();
    let branch = match git(&path, &["symbolic-ref", "--quiet", "--short", "HEAD"])? {
        Ok(out) => json!(crate::schema::js_trim(&out)),
        Err(()) => Value::Null,
    };
    let output = git(
        &path,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?
    .ok()?;
    let hook = match git(&path, &["rev-parse", "--git-path", "hooks/pre-commit"])? {
        Ok(out) => Some(Path::new(&path).join(crate::schema::js_trim(&out))),
        Err(()) => None,
    };
    if hook.is_some_and(|h| h.exists()) {
        return None;
    }
    let operation = match git(&path, &["rev-parse", "--absolute-git-dir"])? {
        Err(()) => Value::Null,
        Ok(dir) => operation(&PathBuf::from(crate::schema::js_trim(&dir))),
    };
    Some(json!({
        "checkout": checkout,
        "branch": branch,
        "changes": changes(&output),
        "operation": operation,
        "hooks": {"preCommit": false},
    }))
}

/// `operationIn`: the rebase, merge or cherry-pick stopped in a git dir.
fn operation(dir: &Path) -> Value {
    if dir.join("rebase-apply/applying").exists() {
        return Value::Null;
    }
    let marks: [(&str, &[&str]); 3] = [
        ("rebase", &["rebase-merge", "rebase-apply"]),
        ("merge", &["MERGE_HEAD"]),
        ("cherry-pick", &["CHERRY_PICK_HEAD"]),
    ];
    marks
        .iter()
        .find(|(_, files)| files.iter().any(|f| dir.join(f).exists()))
        .map_or(Value::Null, |(op, _)| json!(op))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn porcelain_changes_keep_renames_and_conflicts() {
        let out = "?? new file.txt\0R  b.txt\0a.txt\0UU both.txt\0 M x\0";
        assert_eq!(
            Value::Array(changes(out)),
            json!([
                {"path": "new file.txt", "index": "?", "workingTree": "?"},
                {"path": "b.txt", "index": "R", "workingTree": " ", "oldPath": "a.txt"},
                {"path": "both.txt", "index": "U", "workingTree": "U", "conflicted": true},
                {"path": "x", "index": " ", "workingTree": "M"},
            ])
        );
    }
}
