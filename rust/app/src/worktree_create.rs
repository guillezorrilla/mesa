//! `mesa worktrees create` (worktrees/create.ts `createWorktree` through sessions/start/worktree.ts
//! `addWorktree`): a linked worktree for a branch under the profile's location, a new branch
//! started from its base. What this port leaves to the original: a setup, carry or sparse checkout
//! to run (config.rs and projects.rs refuse them), a base to fetch, a custom location, a path a
//! session record could hold, a held lock, and git that does not answer.

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::dispatch::Call;
use crate::git::git;
use crate::opened::absolute;
use crate::output::{fail, say_data, usage_error};

pub fn create(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let (project, branch) = (call.one("project")?, call.one("branch")?);
    let base = call.values.value("base");
    let config = match crate::config::open(call)? {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    let planned = match plan(call, &config, project, branch, base)? {
        Ok(planned) => planned,
        Err((code, message)) => return Some(fail(json, code, &message)),
    };
    let mut data = match make(&planned)? {
        Ok(worktree) => worktree,
        Err(message) => return Some(usage_error(json, &message)),
    };
    data["receipt"] = json!(null);
    let path = planned.path;
    Some(say_data(json, &data, &format!("created {path}")))
}

/// A worktree `createWorktree` would add, every check made.
pub struct Planned {
    repo: String,
    root: String,
    pub path: String,
    pub branch: String,
    base: Option<String>,
    start: Option<String>,
    reused: bool,
    nested: bool,
}

/// `createWorktree`'s checks before git adds anything: `Err` with core's refusal, `None` for
/// the original (a path there already, a fetch, a setup or carry config.rs leaves to it).
pub fn plan(
    call: &Call,
    config: &serde_json::Value,
    project: &str,
    branch: &str,
    base: Option<&str>,
) -> Option<Result<Planned, crate::launch::Refusal>> {
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let Some(entry) = registry.iter().find(|e| e["name"] == project) else {
        let message = format!("no project named {project}; see mesa projects");
        return Some(Err(("not_found", message)));
    };
    let repo = entry["path"].as_str()?;
    // path.join and resolve normalise; a registered path they would change is the original's.
    if absolute(repo)? != repo || base == Some("") {
        return None;
    }
    let root = root(call, config, repo, project)?;
    let name = branch.replace('/', "-");
    if [".", ".."].contains(&name.as_str()) {
        return None;
    }
    let path = format!("{root}/{name}");
    // refuseHeld reads the session store first.
    if Path::new(&path).symlink_metadata().is_ok() && crate::lookups::has_records(call)? {
        return None;
    }
    if !Path::new(repo).join("mesa.yaml").exists() {
        let message =
            format!("no mesa.yaml in {repo}; add one or run mesa register {repo} --create");
        return Some(Err(("not_found", message)));
    }
    let own = crate::projects::project(repo)?;
    let mut settings = config["worktrees"].clone();
    for (key, value) in own["worktrees"].as_object().into_iter().flatten() {
        settings[key] = value.clone();
    }
    // A fetch, a sparse checkout, carried files and scripts are the original's to run.
    let busy = |k: &str| settings[k].as_array().is_some_and(|a| !a.is_empty());
    if settings["fetch"] == true
        || ["sparseDirectories", "carry", "setup", "teardown"]
            .iter()
            .any(|k| busy(k))
    {
        return None;
    }
    let default_base = settings["base"].as_str();
    // requireGitTop: a failed rev-parse, or a folder below the top, is the original's to word.
    if git(repo, &["rev-parse", "--show-prefix"])?.ok()?.trim() != "" {
        return None;
    }
    let ask = |args: &[&str]| -> Option<Option<String>> {
        Some(
            git(repo, args)?
                .ok()
                .map(|out| crate::schema::js_trim(&out).to_owned()),
        )
    };
    if ask(&["check-ref-format", "--branch", branch])?.as_deref() != Some(branch) {
        return Some(Err((
            "usage",
            format!("{branch} is not a valid branch name"),
        )));
    }
    let local = ask(&["show-ref", "--verify", &format!("refs/heads/{branch}")])?;
    let reused = match (&local, base) {
        (Some(local), Some(base)) => {
            let at = ask(&[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{base}^{{commit}}"),
            ])?;
            Some(local.split(' ').next()) == Some(at.as_deref())
        }
        _ => false,
    };
    if local.is_some() && base.is_some() && !reused {
        let message = format!(
            "branch {branch} exists and is reused as it is: drop --base, or pick a new branch"
        );
        return Some(Err(("usage", message)));
    }
    let start = match local {
        Some(_) => None,
        None => match base.or(default_base) {
            Some(base) => Some(base.to_owned()),
            None => match default_start(repo, branch)? {
                Some(base) => Some(base),
                None => {
                    let message =
                        format!("{repo} has no default branch to start from: pass --base");
                    return Some(Err(("usage", message)));
                }
            },
        },
    };
    // withLock waits on a held lock: the original's.
    if Path::new(&format!("{path}.lock"))
        .symlink_metadata()
        .is_ok()
    {
        return None;
    }
    Some(Ok(Planned {
        repo: repo.to_owned(),
        root,
        path,
        branch: branch.to_owned(),
        base: base.map(str::to_owned),
        start,
        reused,
        nested: config["worktrees"]["location"] == "nested",
    }))
}

/// addWorktree under the path's lock, then `ignoreNestedWorktrees`: the worktree `{path,
/// branch, base?}`, or core's usage message.
pub fn make(p: &Planned) -> Option<Result<serde_json::Value, String>> {
    std::fs::create_dir_all(&p.root).ok()?;
    let lock = format!("{}.lock", p.path);
    let added = crate::state::locked_at(Path::new(&lock), || {
        add(&p.repo, &p.root, &p.path, &p.branch, p.start.as_deref())
    })?;
    let made = match added? {
        Ok(()) => p
            .start
            .as_deref()
            .or(if p.reused { p.base.as_deref() } else { None }),
        Err(message) => return Some(Err(message)),
    };
    // ignoreNestedWorktrees: nested worktrees are machine-local.
    if p.nested {
        crate::exclude::exclude(&p.repo, &[".mesa-worktrees".to_owned()])?;
    }
    let mut data = json!({"path": p.path, "branch": p.branch});
    if let Some(made) = made {
        data["base"] = json!(made);
    }
    Some(Ok(data))
}

/// `removeWorktree` of a worktree a failed start made: best effort, its new branch with it.
pub fn discard(p: &Planned) {
    let _ = git_within(&p.repo, &["worktree", "remove", "--force", &p.path]);
    let _ = std::fs::remove_dir_all(&p.path);
    if p.start.is_some() || p.reused {
        let _ = git_within(&p.repo, &["branch", "-D", &p.branch]);
    }
}

/// `worktreeRoot` for the locations config.rs lets through.
fn root(call: &Call, config: &serde_json::Value, repo: &str, project: &str) -> Option<String> {
    let profile_root = crate::profile::path(call, "root")?;
    let profile = Path::new(&profile_root).file_name()?.to_str()?;
    let parent = Path::new(repo).parent()?.to_str()?.trim_end_matches('/');
    Some(match config["worktrees"]["location"].as_str()? {
        "profile" => format!("{}/{project}", crate::profile::path(call, "worktrees")?),
        "sibling" => format!("{parent}/.mesa-worktrees/{profile}/{project}"),
        "nested" => format!("{repo}/.mesa-worktrees/{profile}"),
        _ => return None,
    })
}

/// `defaultBase`: the branch on origin, else origin's default, else the branch the checkout is on.
fn default_start(repo: &str, branch: &str) -> Option<Option<String>> {
    let ask = |args: &[&str]| -> Option<Option<String>> {
        Some(
            git(repo, args)?
                .ok()
                .map(|out| crate::schema::js_trim(&out).to_owned())
                .filter(|out| !out.is_empty()),
        )
    };
    if ask(&[
        "show-ref",
        "--verify",
        &format!("refs/remotes/origin/{branch}"),
    ])?
    .is_some()
    {
        return Some(Some(format!("origin/{branch}")));
    }
    if let Some(base) = ask(&["symbolic-ref", "--short", "-q", "refs/remotes/origin/HEAD"])? {
        return Some(Some(base));
    }
    ask(&["symbolic-ref", "--short", "-q", "HEAD"])
}

/// addWorktree under the path's lock: the listing check, the claim, the branch, then git's add;
/// `Err` with core's usage message, after a failed add removed what it made.
fn add(
    repo: &str,
    root: &str,
    path: &str,
    branch: &str,
    base: Option<&str>,
) -> Option<Result<(), String>> {
    let must = |args: &[&str], why: &str, seconds: u64| -> Option<Result<String, String>> {
        let args = [&["-C", repo], args].concat();
        let ran = crate::process::run("git", &args, seconds)?;
        Some(if ran.ok {
            Ok(ran.stdout)
        } else {
            Err(format!("{why}: {}", ran.detail()?))
        })
    };
    let name = Path::new(path).file_name()?.to_str()?;
    let real = format!("{}/{name}", std::fs::canonicalize(root).ok()?.to_str()?);
    let listed = match must(
        &["worktree", "list", "--porcelain"],
        "cannot list worktrees",
        5,
    )? {
        Ok(listed) => listed,
        Err(message) => return Some(Err(message)),
    };
    if listed
        .trim()
        .split('\n')
        .any(|l| l == format!("worktree {real}"))
    {
        return Some(Err(format!(
            "git lists a worktree at {path} already: pick another branch, or see git worktree list"
        )));
    }
    // claim: a new folder, or an empty one a killed create left.
    if std::fs::create_dir(path).is_err() {
        let empty = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
            && std::fs::read_dir(path).ok()?.next().is_none();
        if !empty {
            return Some(Err(format!(
                "{path} already exists: pick another branch, or remove it"
            )));
        }
    }
    let mut made = false;
    let mut steps = || -> Option<Result<(), String>> {
        if let Some(base) = base {
            let start = [
                "branch",
                "--quiet",
                "--no-track",
                "--end-of-options",
                branch,
                base,
            ];
            if let Err(message) = must(&start, &format!("cannot start {branch} from {base}"), 5)? {
                return Some(Err(message));
            }
            made = true;
            if base == format!("origin/{branch}") {
                let upstream = format!("--set-upstream-to={base}");
                git(repo, &["branch", "--quiet", &upstream, branch])?.ok();
            }
        }
        let add = [
            "worktree",
            "add",
            "--quiet",
            "--end-of-options",
            path,
            branch,
        ];
        Some(must(&add, &format!("cannot check out {branch}"), 60)?.map(|_| ()))
    };
    let result = steps();
    if !matches!(result, Some(Ok(()))) {
        // discard: best effort, as core's.
        let _ = git_within(repo, &["worktree", "remove", "--force", path]);
        let _ = std::fs::remove_dir_all(path);
        if made {
            let _ = git_within(repo, &["branch", "-D", branch]);
        }
    }
    result
}

fn git_within(repo: &str, args: &[&str]) -> Option<Result<String, ()>> {
    crate::git::git_within(repo, args, 60)
}

/// worktrees/create.ts `checkoutWorktree` (mesa open --checkout): `selected`, an existing linked
/// worktree of `project` that no unfinished session uses, on its branch, or on a new one Mesa
/// names when it is detached (its head the base); core's refusal otherwise.
pub fn checkout(
    call: &Call,
    project: &str,
    selected: &str,
) -> Option<Result<serde_json::Value, (&'static str, String)>> {
    let registry = crate::projects::registry(Path::new(&crate::profile::path(call, "registry")?))?;
    let path = match crate::git::resolve_checkout(&registry, project, Some(selected)) {
        Ok(path) => path,
        Err(failed) => return Some(Err((failed.code, failed.message))),
    };
    let entry = registry.iter().find(|e| e["name"] == project)?;
    let root = std::fs::canonicalize(entry["path"].as_str()?)
        .ok()?
        .into_os_string()
        .into_string()
        .ok()?;
    if path == root {
        let message = format!("{path} is the project's own checkout: drop --checkout");
        return Some(Err(("usage", message)));
    }
    let sessions = crate::profile::path(call, "sessions")?;
    let records: Vec<serde_json::Value> = crate::records::readable(Path::new(&sessions))?
        .into_iter()
        .map(serde_json::Value::Object)
        .collect();
    let running = crate::holders::checkout_holders(&records, project, &root, &path);
    if !running.is_empty() {
        let ids: Vec<&str> = running.iter().filter_map(|r| r["id"].as_str()).collect();
        let message = format!(
            "session {} runs in {path}: use it, or stop it first",
            ids.join(", ")
        );
        return Some(Err(("usage", message)));
    }
    // Git may list a worktree by a linked path; the checkout is its real one.
    let listed = match crate::worktrees::listing(&root) {
        Ok(listed) => listed,
        Err(failed) => return Some(Err((failed.code, failed.message))),
    };
    let linked = listed
        .into_iter()
        .find(|w| std::fs::canonicalize(&w.path).is_ok_and(|p| p.to_str() == Some(path.as_str())));
    if let Some(branch) = linked.as_ref().and_then(|w| w.branch.clone()) {
        return Some(Ok(json!({"path": path, "branch": branch})));
    }
    let branch = crate::open_session::session_branch_name()?;
    let made = match crate::git::command(&path, &["switch", "--quiet", "-c", &branch], 5) {
        Ok(made) => made,
        Err(failed) => return Some(Err((failed.code, failed.message))),
    };
    if !made.ok {
        let detail = made.detail().unwrap_or_default();
        let message = format!("cannot start {branch} in {path}: {detail}");
        return Some(Err(("usage", message)));
    }
    let mut worktree = json!({"path": path, "branch": branch});
    if let Some(head) = linked.and_then(|w| w.head) {
        worktree["base"] = json!(head);
    }
    Some(Ok(worktree))
}
