//! The git commands that change a project's root checkout and keep no receipt (git/changes.ts,
//! git/branches.ts, git/stash.ts): stage, unstage, commit, branch create|checkout|delete and stash
//! create, each the same git calls core makes, in its order, in the root or a selected worktree
//! (`--checkout`); a branch checkout is refused while a session holds the checkout. A hunk and
//! anything git.rs leaves go to the original.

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
        return None;
    }
    if given("expect") {
        return Some(usage_error(json, "--expect needs --hunk"));
    }
    let project = call.one("project")?;
    // ctx.open(), then each action's own checks before resolveCheckout.
    if let Err(code) = crate::config::open(call)? {
        return Some(code);
    }
    let path = match call.name.as_str() {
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
            let sessions = crate::profile::path(call, "sessions")?;
            let records: Vec<Value> = match crate::session_goals::list(Path::new(&sessions))? {
                Ok(records) => records.into_iter().map(Value::Object).collect(),
                Err(failed) => return Some(failed.answer(json)),
            };
            let project = checkout["project"].as_str()?;
            let registry =
                crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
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
    use super::relative_file;

    #[test]
    fn refuses_paths_out_of_the_repository() {
        assert!(relative_file("src/a.rs"));
        for bad in ["", "/etc", "a//b", "./a", "a/../b", ".GIT/config", "a/"] {
            assert!(!relative_file(bad), "{bad}");
        }
    }
}
