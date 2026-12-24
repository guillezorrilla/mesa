//! The git commands that change a project's root checkout and keep no receipt (git/changes.ts,
//! git/branches.ts, git/stash.ts): stage, unstage, commit, branch create|checkout|delete and stash
//! create, each the same git calls core makes, in its order, in the root or a selected worktree
//! (`--checkout`); a branch checkout is refused while a session holds the checkout; one hunk of
//! a path staged or unstaged alone (git/hunk.ts `changeGitHunk`).

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data};
use crate::git::command::{PATCH_FLAGS, checked_branch, command, commit};
use crate::shared::process::Ran;

pub const ANSWERED: [&str; 7] = [
    "git stage",
    "git unstage",
    "git commit",
    "git branch create",
    "git branch checkout",
    "git branch delete",
    "git stash create",
];

pub fn answer(call: &Call) -> Option<ExitCode> {
    Some(answered(call).unwrap_or_else(|failure| failure.answer(call.json)))
}

/// A usage refusal in core's words.
fn refused(message: impl Into<String>) -> Failure {
    Failure::new("usage", message)
}

/// gitCommand's `detail`: what git said, else how it failed.
fn detail(ran: &Ran) -> &str {
    ran.detail().unwrap_or_default()
}

fn answered(call: &Call) -> Result<ExitCode, Failure> {
    let json = call.json;
    let given = |flag: &str| call.values.given(flag);
    if given("hunk") {
        if let Some(value) = call.values.value("hunk")
            && crate::sessions::record::lookups::whole(value).is_none()
        {
            return Err(refused(format!(
                "--hunk must be a whole number, not {value}"
            )));
        }
    } else if given("expect") {
        return Err(refused("--expect needs --hunk"));
    }
    let project = call.arg("project");
    // ctx.open(), then each action's own checks before resolveCheckout.
    let file = crate::profile::context::path_of(call, "config");
    if crate::profile::config::read(Path::new(&file))?.is_none() {
        let message = crate::profile::config::not_found(Path::new(&file));
        return Err(Failure::new("not_found", message));
    }
    let hunk = call
        .values
        .value("hunk")
        .and_then(crate::sessions::record::lookups::whole);
    let path = call.arg("path");
    let stages = matches!(call.name.as_str(), "git stage" | "git unstage");
    // changeGitHunk checks the path after it resolves the checkout.
    if stages && hunk.is_none() && !relative(path) {
        return Err(refused("path must be a repository-relative file"));
    }
    // The CLI passes a missing --message as empty.
    let message = call.values.value("message");
    if call.name == "git commit" {
        let message = message.unwrap_or_default();
        if crate::shared::formats::schema::js_trim(message).is_empty() || message.contains('\0') {
            return Err(refused(
                "commit message must be nonempty and contain no NUL",
            ));
        }
    }
    if call.name == "git stash create" && message.is_some_and(|m| m.contains('\0')) {
        return Err(refused("stash message cannot contain NUL"));
    }
    let checkout = match crate::git::command::selected_checkout(call, project) {
        Ok(checkout) => checkout,
        Err(code) => return Ok(code),
    };
    // A resolved checkout has its path.
    let root = checkout["path"].as_str().unwrap_or_default().to_owned();
    match (call.name.as_str(), hunk) {
        ("git stage" | "git unstage", Some(hunk)) => {
            if !relative(path) {
                return Err(refused("path must be a repository-relative file"));
            }
            let expect = call.values.value("expect");
            change_hunk(
                json,
                checkout,
                path,
                hunk,
                expect,
                call.name == "git unstage",
            )
        }
        ("git stage" | "git unstage", None) => {
            let spec = git_path::port::literal_path(path.to_owned()).map_err(refused)?;
            let action = if call.name == "git stage" {
                "stage"
            } else {
                "unstage"
            };
            let args: Vec<&str> = if action == "stage" {
                vec!["add", "-A", "--", &spec]
            } else if command(&root, &["rev-parse", "--verify", "HEAD"], 5)?.ok {
                vec!["restore", "--staged", "--", &spec]
            } else {
                vec!["rm", "--cached", "-f", "--", &spec]
            };
            let ran = command(&root, &args, 15)?;
            if !ran.ok {
                return Err(refused(format!("cannot {action} {path}: {}", detail(&ran))));
            }
            let data =
                json!({"checkout": checkout, "path": path, "action": action, "receipt": null});
            let done = if action == "stage" {
                "staged"
            } else {
                "unstaged"
            };
            Ok(say_data(json, &data, &format!("{done} {path}")))
        }
        ("git commit", _) => {
            let message = message.unwrap_or_default();
            let ran = command(&root, &["commit", "-m", message], 60)?;
            if !ran.ok {
                return Err(refused(format!("cannot commit: {}", detail(&ran))));
            }
            let oid = command(&root, &["rev-parse", "HEAD"], 5)?;
            if !oid.ok {
                let why = format!("commit succeeded but HEAD is unreadable: {}", detail(&oid));
                return Err(Failure::internal(why));
            }
            let oid = crate::shared::formats::schema::js_trim(&oid.stdout).to_owned();
            let summary = message.split('\n').next().unwrap_or_default();
            let text = format!("committed {}", oid.get(..7).unwrap_or(&oid));
            let data =
                json!({"checkout": checkout, "oid": oid, "summary": summary, "receipt": null});
            Ok(say_data(json, &data, &text))
        }
        ("git stash create", _) => {
            let before = top_stash(&root)?;
            let mut args = vec!["stash", "push", "-u"];
            if let Some(m) =
                message.filter(|m| !crate::shared::formats::schema::js_trim(m).is_empty())
            {
                args.extend(["-m", m]);
            }
            let ran = command(&root, &args, 60)?;
            if !ran.ok {
                return Err(refused(format!("cannot stash changes: {}", detail(&ran))));
            }
            let after = top_stash(&root)?;
            if after == before {
                let data = json!({"checkout": checkout, "created": false, "receipt": null});
                return Ok(say_data(json, &data, "no changes to stash"));
            }
            let Some(oid) = after else {
                let why = "stash reported success but its ref is missing";
                return Err(Failure::internal(why));
            };
            let text = format!("stashed {}", oid.get(..7).unwrap_or(&oid));
            let data = json!({"checkout": checkout, "created": true, "oid": oid, "receipt": null});
            Ok(say_data(json, &data, &text))
        }
        _ => branch(call, checkout, &root),
    }
}

/// `changeGitBranch`: git checks the name, then the action.
fn branch(call: &Call, checkout: Value, root: &str) -> Result<ExitCode, Failure> {
    let json = call.json;
    let name = call.arg("name");
    // Only git branch create, checkout and delete reach here.
    let action = call.name.strip_prefix("git branch ").unwrap_or_default();
    checked_branch(root, name)?.map_err(refused)?;
    let oid;
    let args: Vec<&str> = match action {
        "create" => {
            let base = call.values.value("base").unwrap_or("HEAD");
            if base.is_empty() || base.contains('\0') {
                return Err(refused("commit ref is required"));
            }
            oid = commit(root, base)?;
            vec!["branch", "--no-track", "--", name, &oid]
        }
        "checkout" => {
            not_held(call, &checkout, root)?;
            vec!["switch", "--", name]
        }
        _ => vec!["branch", "-d", "--", name],
    };
    let ran = command(root, &args, 30)?;
    if !ran.ok {
        return Err(refused(format!(
            "cannot {action} branch {name}: {}",
            detail(&ran)
        )));
    }
    let done = match action {
        "create" => "created",
        "checkout" => "checked out",
        _ => "deleted",
    };
    let data = json!({"checkout": checkout, "name": name, "action": action, "receipt": null});
    Ok(say_data(json, &data, &format!("{done} branch {name}")))
}

/// Refuses to change what is checked out at `root` under a session that still works there.
pub(crate) fn not_held(call: &Call, checkout: &Value, root: &str) -> Result<(), Failure> {
    // checkoutHolder: the newest unfinished session using the checkout (store.list()).
    let sessions = crate::profile::context::path_of(call, "sessions");
    let records: Vec<Value> = crate::sessions::record::store::listed(Path::new(&sessions))?
        .into_iter()
        .map(Value::Object)
        .collect();
    let project = checkout["project"].as_str().unwrap_or_default();
    let registry = crate::profile::context::path_of(call, "registry");
    let registry = crate::projects::registry::registry_read(Path::new(&registry))?;
    // resolveCheckout found the project registered.
    let registered = registry
        .iter()
        .find(|e| e["name"] == project)
        .and_then(|e| e["path"].as_str())
        .unwrap_or_default();
    let holders =
        crate::sessions::record::holders::checkout_holders(&records, project, registered, root);
    if let Some(holder) = holders.last() {
        let id = holder["id"].as_str().unwrap_or_default();
        let why = format!("session {id} still uses {root}; stop it before switching branches");
        return Err(refused(why));
    }
    Ok(())
}

/// `patchHunks`: a file's patch split at its `@@` lines, the header before the first (without
/// a mode change, its own change) and each hunk.
fn patch_hunks(patch: &str) -> (Vec<&str>, Vec<Vec<&str>>) {
    let lines: Vec<&str> = patch
        .strip_suffix('\n')
        .unwrap_or(patch)
        .split('\n')
        .collect();
    let Some(first) = lines.iter().position(|l| l.starts_with("@@")) else {
        return (lines, Vec::new());
    };
    let mut hunks: Vec<Vec<&str>> = Vec::new();
    for line in &lines[first..] {
        if line.starts_with("@@") {
            hunks.push(vec![line]);
        } else if let Some(last) = hunks.last_mut() {
            last.push(line);
        }
    }
    let header = lines[..first]
        .iter()
        .filter(|l| !l.starts_with("old mode ") && !l.starts_with("new mode "))
        .copied()
        .collect();
    (header, hunks)
}

/// `rangeOf` (diffLines read from the start, then hunkRange): `-<first old>,<count> +<first new>,<count>`,
/// a side with no lines starting at 0.
fn range_of(hunk: &[&str]) -> String {
    let (mut old, mut new, mut in_hunk) = (0u64, 0u64, false);
    let (mut olds, mut news) = (Vec::new(), Vec::new());
    for line in hunk {
        match line.as_bytes().first() {
            Some(b'+') if in_hunk => {
                news.push(new);
                new += 1;
            }
            Some(b'-') if in_hunk => {
                olds.push(old);
                old += 1;
            }
            Some(b' ') if in_hunk => {
                olds.push(old);
                news.push(new);
                old += 1;
                new += 1;
            }
            _ => {
                if let Some((o, n)) = hunk_start(line) {
                    (in_hunk, old, new) = (true, o, n);
                } else if line.starts_with("diff ") {
                    in_hunk = false;
                }
            }
        }
    }
    let side = |l: &[u64]| format!("{},{}", l.first().copied().unwrap_or(0), l.len());
    format!("-{} +{}", side(&olds), side(&news))
}

/// `/^@@ -(\d+)(?:,\d+)? \+(\d+)/`: a hunk header's first old and new line.
fn hunk_start(line: &str) -> Option<(u64, u64)> {
    let digits = |s: &str| -> Option<(u64, usize)> {
        let n = s.bytes().take_while(u8::is_ascii_digit).count();
        (n > 0).then_some(())?;
        Some((s[..n].parse().ok()?, n))
    };
    let rest = line.strip_prefix("@@ -")?;
    let (old, n) = digits(rest)?;
    let mut rest = &rest[n..];
    if let Some(r) = rest.strip_prefix(',') {
        let (_, m) = digits(r)?;
        rest = &r[m..];
    }
    let (new, _) = digits(rest.strip_prefix(" +")?)?;
    Some((old, new))
}

/// `changeGitHunk`: hunk `index` of the path's unstaged diff (staged, to unstage) applied alone
/// to the index, refused before anything is applied when it is gone or not the range expected.
fn change_hunk(
    json: bool,
    checkout: Value,
    path: &str,
    index: u64,
    expect: Option<&str>,
    staged: bool,
) -> Result<ExitCode, Failure> {
    let root = checkout["path"].as_str().unwrap_or_default().to_owned();
    let spec = git_path::port::literal_path(path.to_owned()).map_err(refused)?;
    let mut args = vec!["diff"];
    args.extend(PATCH_FLAGS);
    args.extend(["--src-prefix=a/", "--dst-prefix=b/"]);
    if staged {
        args.push("--cached");
    }
    args.extend(["--", &spec]);
    let read = command(&root, &args, 15)?;
    if !read.ok {
        return Err(refused(format!("cannot read Git diff: {}", detail(&read))));
    }
    let (header, hunks) = patch_hunks(&read.stdout);
    let side = if staged { "staged" } else { "unstaged" };
    let Some(hunk) = usize::try_from(index).ok().and_then(|i| hunks.get(i)) else {
        let why = format!(
            "{path} has no hunk {index} in its {side} diff, which has {}; read the diff again",
            hunks.len()
        );
        return Err(refused(why));
    };
    let range = range_of(hunk);
    if let Some(expect) = expect.filter(|e| *e != range) {
        let why =
            format!("hunk {index} of {path} is now {range}, not {expect}; read the diff again");
        return Err(refused(why));
    }
    let patch = format!("{}\n", [header, hunk.clone()].concat().join("\n"));
    let mut apply = vec!["-C", root.as_str(), "apply", "--cached"];
    if staged {
        apply.push("--reverse");
    }
    apply.push("-");
    let Some(ran) = crate::shared::process::run_input("git", &apply, 15, Some(patch.as_bytes()))
    else {
        return Err(Failure::internal("git did not answer within 15 s"));
    };
    let action = if staged { "unstage" } else { "stage" };
    if !ran.ok {
        let why = format!("cannot {action} hunk {index} of {path}: {}", detail(&ran));
        return Err(refused(why));
    }
    let done = if staged { "unstaged" } else { "staged" };
    let data = json!({"checkout": checkout, "path": path, "action": action, "hunk": index, "receipt": null});
    Ok(say_data(
        json,
        &data,
        &format!("{done} hunk {index} of {path}"),
    ))
}

/// Whether `path` stays inside the repository.
fn relative(path: &str) -> bool {
    git_path::port::relative_file_path(path.to_owned()).is_ok()
}

/// `topStash`: refs/stash's oid, if any.
fn top_stash(root: &str) -> Result<Option<String>, Failure> {
    let ran = command(root, &["rev-parse", "--verify", "--quiet", "refs/stash"], 5)?;
    Ok(ran
        .ok
        .then(|| crate::shared::formats::schema::js_trim(&ran.stdout).to_owned()))
}

#[cfg(test)]
mod tests {
    use super::{range_of, relative};

    #[test]
    fn names_a_hunk_by_its_lines() {
        assert_eq!(
            range_of(&["@@ -3,2 +3,3 @@", " a", "-b", "+c", "+d"]),
            "-3,2 +3,3"
        );
        assert_eq!(range_of(&["@@ -0,0 +1,2 @@", "+a", "+b"]), "-0,0 +1,2");
        assert_eq!(
            range_of(&["@@ -1 +1 @@", "-a", "+b", "\\ No newline at end of file"]),
            "-1,1 +1,1"
        );
    }

    #[test]
    fn refuses_paths_out_of_the_repository() {
        assert!(relative("src/a.rs"));
        for bad in ["", "/etc", "a//b", "./a", "a/../b", ".GIT/config", "a/"] {
            assert!(!relative(bad), "{bad}");
        }
    }
}
