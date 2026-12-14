//! The git commands that change a project's root checkout and keep no receipt (git/changes.ts,
//! git/branches.ts, git/stash.ts): stage, unstage, commit, branch create|checkout|delete and stash
//! create, each the same git calls core makes, in its order, in the root or a selected worktree
//! (`--checkout`); a branch checkout is refused while a session holds the checkout; one hunk of
//! a path staged or unstaged alone (git/hunk.ts `changeGitHunk`). Anything git.rs leaves goes to
//! the original.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};

use crate::dispatch::Call;
use crate::output::{fail, say_data, usage_error};
use crate::process::Ran;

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
    let json = call.json;
    let given = |flag: &str| call.values.given(flag);
    if given("hunk") {
        if let Some(code) = crate::lookups::whole_flag(call, "hunk") {
            return Some(code);
        }
    } else if given("expect") {
        return Some(usage_error(json, "--expect needs --hunk"));
    }
    let project = call.one("project")?;
    // ctx.open(), then each action's own checks before resolveCheckout.
    if let Err(code) = crate::config::loaded(call) {
        return Some(code);
    }
    let hunk = call.values.value("hunk").and_then(crate::lookups::whole);
    let path = match call.name.as_str() {
        // changeGitHunk checks the path after it resolves the checkout.
        "git stage" | "git unstage" if hunk.is_some() => call.one("path"),
        "git stage" | "git unstage" => {
            let path = call.one("path")?;
            if !relative_file(path) {
                return Some(usage_error(json, "path must be a repository-relative file"));
            }
            Some(path)
        }
        _ => None,
    };
    let message = call.values.value("message");
    if call.name == "git commit" {
        let message = message?;
        if crate::schema::js_trim(message).is_empty() || message.contains('\0') {
            let why = "commit message must be nonempty and contain no NUL";
            return Some(usage_error(json, why));
        }
    }
    if call.name == "git stash create" && message.is_some_and(|m| m.contains('\0')) {
        return Some(usage_error(json, "stash message cannot contain NUL"));
    }
    let checkout = match crate::git::selected_checkout(call, project)? {
        Ok(checkout) => checkout,
        Err(code) => return Some(code),
    };
    let root = checkout["path"].as_str()?.to_owned();
    let refuse = |message: String| Some(usage_error(json, &message));
    match call.name.as_str() {
        "git stage" | "git unstage" if hunk.is_some() => {
            let path = path?;
            if !relative_file(path) {
                return Some(usage_error(json, "path must be a repository-relative file"));
            }
            change_hunk(
                json,
                checkout,
                path,
                hunk?,
                call.values.value("expect"),
                call.name == "git unstage",
            )
        }
        "git stage" | "git unstage" => {
            let path = path?;
            let spec = format!(":(literal){path}");
            let action = if call.name == "git stage" {
                "stage"
            } else {
                "unstage"
            };
            let args: Vec<&str> = if action == "stage" {
                vec!["add", "-A", "--", &spec]
            } else if git(&root, &["rev-parse", "--verify", "HEAD"], 5)?.ok {
                vec!["restore", "--staged", "--", &spec]
            } else {
                vec!["rm", "--cached", "-f", "--", &spec]
            };
            let ran = match write(json, &root, &args, 15) {
                Ok(ran) => ran,
                Err(code) => return Some(code),
            };
            if !ran.ok {
                return refuse(format!("cannot {action} {path}: {}", ran.detail()?));
            }
            let data =
                json!({"checkout": checkout, "path": path, "action": action, "receipt": null});
            let done = if action == "stage" {
                "staged"
            } else {
                "unstaged"
            };
            Some(say_data(json, &data, &format!("{done} {path}")))
        }
        "git commit" => {
            let message = message?;
            let ran = match write(json, &root, &["commit", "-m", message], 60) {
                Ok(ran) => ran,
                Err(code) => return Some(code),
            };
            if !ran.ok {
                return refuse(format!("cannot commit: {}", ran.detail()?));
            }
            let oid = git(&root, &["rev-parse", "HEAD"], 5)?;
            if !oid.ok {
                let why = format!("commit succeeded but HEAD is unreadable: {}", oid.detail()?);
                return Some(fail(json, "internal", &why));
            }
            let oid = crate::schema::js_trim(&oid.stdout).to_owned();
            let summary = message.split('\n').next().unwrap_or_default();
            let text = format!("committed {}", oid.get(..7).unwrap_or(&oid));
            let data =
                json!({"checkout": checkout, "oid": oid, "summary": summary, "receipt": null});
            Some(say_data(json, &data, &text))
        }
        "git stash create" => {
            let before = top_stash(&root)?;
            let mut args = vec!["stash", "push", "-u"];
            if let Some(m) = message.filter(|m| !crate::schema::js_trim(m).is_empty()) {
                args.extend(["-m", m]);
            }
            let ran = match write(json, &root, &args, 60) {
                Ok(ran) => ran,
                Err(code) => return Some(code),
            };
            if !ran.ok {
                return refuse(format!("cannot stash changes: {}", ran.detail()?));
            }
            let after = top_stash(&root)?;
            if after == before {
                let data = json!({"checkout": checkout, "created": false, "receipt": null});
                return Some(say_data(json, &data, "no changes to stash"));
            }
            let Some(oid) = after else {
                let why = "stash reported success but its ref is missing";
                return Some(fail(json, "internal", why));
            };
            let text = format!("stashed {}", oid.get(..7).unwrap_or(&oid));
            let data = json!({"checkout": checkout, "created": true, "oid": oid, "receipt": null});
            Some(say_data(json, &data, &text))
        }
        _ => branch(call, checkout, &root),
    }
}

/// `changeGitBranch`: git checks the name, then the action.
fn branch(call: &Call, checkout: Value, root: &str) -> Option<ExitCode> {
    let json = call.json;
    let name = call.one("name")?;
    let action = call.name.strip_prefix("git branch ")?;
    if name.is_empty() || name.contains('\0') {
        return Some(usage_error(json, "branch name is required"));
    }
    let checked = git(root, &["check-ref-format", "--branch", name], 5)?;
    if !checked.ok || crate::schema::js_trim(&checked.stdout) != name {
        return Some(usage_error(
            json,
            &format!("{name} is not a valid branch name"),
        ));
    }
    let oid;
    let args: Vec<&str> = match action {
        "create" => {
            let base = call.values.value("base").unwrap_or("HEAD");
            if base.is_empty() || base.contains('\0') {
                return Some(usage_error(json, "commit ref is required"));
            }
            let spec = format!("{base}^{{commit}}");
            let found = git(
                root,
                &["rev-parse", "--verify", "--end-of-options", &spec],
                5,
            )?;
            if !found.ok {
                let why = format!("invalid commit ref {base}: {}", found.detail()?);
                return Some(usage_error(json, &why));
            }
            oid = crate::schema::js_trim(&found.stdout).to_owned();
            vec!["branch", "--no-track", "--", name, &oid]
        }
        "checkout" => {
            // checkoutHolder: the newest unfinished session using the checkout (store.list()).
            let sessions = crate::profile::path_of(call, "sessions");
            let records: Vec<Value> = match crate::session_goals::list(Path::new(&sessions))? {
                Ok(records) => records.into_iter().map(Value::Object).collect(),
                Err(failed) => return Some(failed.answer(json)),
            };
            let project = checkout["project"].as_str()?;
            let registry =
                crate::projects::registry(Path::new(&crate::profile::path_of(call, "registry")))?;
            let entry = registry.iter().find(|e| e["name"] == project)?;
            let holders =
                crate::holders::checkout_holders(&records, project, entry["path"].as_str()?, root);
            if let Some(holder) = holders.last() {
                let id = holder["id"].as_str()?;
                let why =
                    format!("session {id} still uses {root}; stop it before switching branches");
                return Some(usage_error(json, &why));
            }
            vec!["switch", "--", name]
        }
        _ => vec!["branch", "-d", "--", name],
    };
    let ran = match write(json, root, &args, 30) {
        Ok(ran) => ran,
        Err(code) => return Some(code),
    };
    if !ran.ok {
        let why = format!("cannot {action} branch {name}: {}", ran.detail()?);
        return Some(usage_error(json, &why));
    }
    let done = match action {
        "create" => "created",
        "checkout" => "checked out",
        _ => "deleted",
    };
    let data = json!({"checkout": checkout, "name": name, "action": action, "receipt": null});
    Some(say_data(json, &data, &format!("{done} branch {name}")))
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
) -> Option<ExitCode> {
    let root = checkout["path"].as_str()?.to_owned();
    let spec = format!(":(literal){path}");
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--find-renames",
        "--src-prefix=a/",
        "--dst-prefix=b/",
    ];
    if staged {
        args.push("--cached");
    }
    args.extend(["--", &spec]);
    let read = git(&root, &args, 15)?;
    if !read.ok {
        let why = format!("cannot read Git diff: {}", read.detail()?);
        return Some(usage_error(json, &why));
    }
    let (header, hunks) = patch_hunks(&read.stdout);
    let side = if staged { "staged" } else { "unstaged" };
    let Some(hunk) = usize::try_from(index).ok().and_then(|i| hunks.get(i)) else {
        let why = format!(
            "{path} has no hunk {index} in its {side} diff, which has {}; read the diff again",
            hunks.len()
        );
        return Some(usage_error(json, &why));
    };
    let range = range_of(hunk);
    if let Some(expect) = expect.filter(|e| *e != range) {
        let why =
            format!("hunk {index} of {path} is now {range}, not {expect}; read the diff again");
        return Some(usage_error(json, &why));
    }
    let patch = format!("{}\n", [header, hunk.clone()].concat().join("\n"));
    let mut apply = vec!["-C", root.as_str(), "apply", "--cached"];
    if staged {
        apply.push("--reverse");
    }
    apply.push("-");
    let Some(ran) = crate::process::run_input("git", &apply, 15, Some(patch.as_bytes())) else {
        return Some(fail(json, "internal", "git did not answer within 15 s"));
    };
    let action = if staged { "unstage" } else { "stage" };
    if !ran.ok {
        let why = format!("cannot {action} hunk {index} of {path}: {}", ran.detail()?);
        return Some(usage_error(json, &why));
    }
    let done = if staged { "unstaged" } else { "staged" };
    let data = json!({"checkout": checkout, "path": path, "action": action, "hunk": index, "receipt": null});
    Some(say_data(
        json,
        &data,
        &format!("{done} hunk {index} of {path}"),
    ))
}

/// `relativeFilePath`: no absolute path, empty part, `.`, `..` or `.git`.
fn relative_file(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\0')
        && !path
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == ".." || p.eq_ignore_ascii_case(".git"))
}

/// `topStash`: refs/stash's oid, if any.
fn top_stash(root: &str) -> Option<Option<String>> {
    let ran = git(root, &["rev-parse", "--verify", "--quiet", "refs/stash"], 5)?;
    Some(
        ran.ok
            .then(|| crate::schema::js_trim(&ran.stdout).to_owned()),
    )
}

fn git(cwd: &str, args: &[&str], seconds: u64) -> Option<Ran> {
    crate::process::run("git", &[&["-C", cwd], args].concat(), seconds)
}

/// The call that changes the checkout: past its timeout core says so; the original never runs it
/// again. shortcut: output that is not UTF-8 reads as the timeout here, upgrade if a path needs it.
fn write(json: bool, cwd: &str, args: &[&str], seconds: u64) -> Result<Ran, ExitCode> {
    git(cwd, args, seconds).ok_or_else(|| {
        let message = format!("git did not answer within {seconds} s");
        fail(json, "internal", &message)
    })
}

#[cfg(test)]
mod tests {
    use super::{range_of, relative_file};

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
        assert!(relative_file("src/a.rs"));
        for bad in ["", "/etc", "a//b", "./a", "a/../b", ".GIT/config", "a/"] {
            assert!(!relative_file(bad), "{bad}");
        }
    }
}
