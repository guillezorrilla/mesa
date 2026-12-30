//! What a checkout adds to the branch it left, so requests outlive the session's own commits.
use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::git::command::{commit_oid, git, has_commit, said, worktrees};
use crate::worktrees::list::default_branch;

pub(super) struct Base {
    pub head: Option<String>,
    /// The commit whose operations count as already there.
    pub commit: String,
    pub changes: Vec<Value>,
}

/// `linked` is the commit last reviewed in API Studio, for work done on the default branch.
pub(super) fn read(call: &Call, checkout: &Value, linked: Option<&str>, status: &[Value]) -> Base {
    let root = checkout["path"].as_str().unwrap_or_default();
    let line = |args: &[&str]| said(root, args).ok().flatten();
    let Some(head) = line(&["rev-parse", "--verify", "--quiet", "HEAD"]) else {
        return Base {
            head: None,
            commit: "HEAD".into(),
            changes: status.to_vec(),
        };
    };
    let project = checkout["project"].as_str().unwrap_or_default();
    let commit = worktrees(root)
        .and_then(|rows| rows.into_iter().next())
        .and_then(|(main, branch)| default_branch(call, project, &main).flatten().or(branch))
        .and_then(|branch| commit_oid(root, &branch)?.ok())
        .and_then(|tip| line(&["merge-base", &tip, "HEAD"]))
        .filter(|fork| *fork != head)
        .or_else(|| {
            linked
                .filter(|commit| has_commit(root, &head, commit))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| head.clone());
    let mut changes = BTreeMap::new();
    if commit != head
        && let Some(Ok(listed)) = git(
            root,
            &["diff", "--name-status", "-z", "-M", &commit, "HEAD"],
        )
    {
        for change in committed(&listed) {
            changes.insert(
                change["path"].as_str().unwrap_or_default().to_owned(),
                change,
            );
        }
    }
    for change in status {
        let Some(path) = change["path"].as_str() else {
            continue;
        };
        let mut change = change.clone();
        // A file renamed in a commit and edited since is still compared with its old path.
        if change["oldPath"].is_null()
            && let Some(old) = changes.get(path).and_then(|was| was.get("oldPath"))
        {
            change["oldPath"] = old.clone();
        }
        changes.insert(path.to_owned(), change);
    }
    Base {
        head: Some(head),
        commit,
        changes: changes.into_values().collect(),
    }
}

/// `git diff --name-status -z` as the changes `git status` lists.
fn committed(listed: &str) -> Vec<Value> {
    let mut fields = listed.split('\0');
    let mut out = vec![];
    while let Some(kind) = fields.next().and_then(|field| field.get(..1)) {
        let Some(first) = fields.next() else { break };
        let mut change = json!({"path":first, "index":kind, "workingTree":" "});
        if matches!(kind, "R" | "C") {
            let Some(path) = fields.next() else { break };
            change["path"] = json!(path);
            change["oldPath"] = json!(first);
        }
        out.push(change);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_sync_reads_committed_moves_and_removals() {
        assert_eq!(
            committed("M\0a.ts\0R096\0old.ts\0new.ts\0D\0gone.ts\0"),
            [
                json!({"path":"a.ts","index":"M","workingTree":" "}),
                json!({"path":"new.ts","oldPath":"old.ts","index":"R","workingTree":" "}),
                json!({"path":"gone.ts","index":"D","workingTree":" "}),
            ]
        );
        assert!(committed("").is_empty());
    }
}
