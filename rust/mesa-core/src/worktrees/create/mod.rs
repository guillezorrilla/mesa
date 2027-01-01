//! `mesa worktrees create` (worktrees/create.ts `createWorktree` through sessions/start/worktree.ts
//! `addWorktree`): a linked worktree for a branch under the profile's location, a new branch
//! started from its base, its base fetched first, then its sparse checkout, carried files
//! (worktrees/create/carry.rs) and setup; a session's start (`plan`, then `make` and `setup`) the same. Git that
//! does not answer is an internal error; a session's start leaves a `setupWhile: parallel` setup
//! and an unapproved one to its caller.

pub mod carry;
pub mod fetch;
pub(crate) mod patch;

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::dispatch::Call;
use crate::cli::output::{Failure, say_data, usage_error};
use crate::git::command::{git, origin_default, said};
use crate::sessions::record::opened::absolute;

pub fn create(call: &Call) -> Option<ExitCode> {
    let json = call.json;
    let (project, branch) = (call.arg("project"), call.arg("branch"));
    let base = call.values.value("base");
    if let Err(failure) = crate::bots::projects::keep_caller(call, project, "make a worktree") {
        return Some(failure.answer(json));
    }
    let config = match crate::profile::config::loaded(call) {
        Ok(config) => config,
        Err(code) => return Some(code),
    };
    // What git or a file under the worktree did not answer as core expects.
    let unsure = |what: &str| {
        let message = format!("mesa worktrees create could not {what} for {project}");
        Some(crate::cli::output::fail(json, "internal", &message))
    };
    let planned = match prepare(call, &config, project, branch, base) {
        Some(Ok(planned)) => planned,
        Some(Err(failure)) => return Some(failure.answer(json)),
        None => return unsure("read the project or its repository"),
    };
    let (mut data, warning) = match make(&planned) {
        Some(Ok(made)) => made,
        Some(Err(failure)) => return Some(failure.answer(json)),
        None => return unsure("add the worktree"),
    };
    match setup(&planned) {
        Some(Ok(())) => {}
        Some(Err(message)) => return Some(usage_error(json, &message)),
        None => return unsure("run the setup"),
    }
    let mut text = format!("created {}", planned.path);
    if let Some(warning) = warning {
        text = format!("{text}\nwarning: {warning}");
        data["warning"] = json!(warning);
    }
    data["receipt"] = json!(null);
    Some(say_data(json, &data, &text))
}

/// `worktreeCommand` of the setup `createWorktree` runs last, when there is one: setup may write
/// user data, so a failure leaves the checkout for a rerun, in core's usage message. Another
/// person's patch goes in after it, so setup, which asks nobody, runs none of it.
pub fn setup(p: &Planned) -> Option<Result<(), String>> {
    if !p.setup.is_empty() && !p.beside {
        let ran = run_script(&p.path, &p.setup, "setup")?;
        if ran.is_err() {
            return Some(ran);
        }
    }
    Some(p.patched(patch::apply).map_err(|failure| {
        if p.setup.is_empty() {
            discard(p);
            return failure.message;
        }
        format!("{}; kept {}, where setup ran", failure.message, p.path)
    }))
}

/// settings.ts `worktreeScript`: the project's own `kind` script once approved, else the profile's.
pub fn script(
    config: &serde_json::Value,
    own: &serde_json::Value,
    entry: &serde_json::Value,
    kind: &str,
) -> Result<Vec<String>, Failure> {
    let words = |v: &serde_json::Value| -> Vec<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|w| w.as_str().map(str::to_owned))
            .collect()
    };
    if own["worktrees"].get(kind).is_none() {
        return Ok(words(&config["worktrees"][kind]));
    }
    match crate::projects::trust::unapproved(own, entry, kind) {
        Some(failure) => Err(failure),
        None => Ok(words(&own["worktrees"][kind])),
    }
}

/// create.ts `worktreeCommand`: `argv` run in the checkout at `path` (two minutes at most), or
/// core's usage message when it fails or none is configured.
pub fn run_script(path: &str, argv: &[String], kind: &str) -> Option<Result<(), String>> {
    let Some((program, args)) = argv.split_first() else {
        return Some(Err(format!("no worktree {kind} command is configured")));
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (detail, missing) =
        match crate::shared::process::exec_at(program, &args, 120, None, Some(path))? {
            crate::shared::process::Outcome::Done(_) => return Some(Ok(())),
            crate::shared::process::Outcome::Missing(d) => (d, true),
            crate::shared::process::Outcome::TimedOut(d)
            | crate::shared::process::Outcome::Failed(d) => (d, false),
        };
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    let hint = missing
        .then(|| crate::projects::trust::one_string_hint(&words))
        .flatten()
        .map(|h| format!(" ({h})"))
        .unwrap_or_default();
    let left = if Path::new(path).symlink_metadata().is_ok() {
        "remains"
    } else {
        "is missing"
    };
    Some(Err(format!(
        "{kind} failed in {path}: {detail}{hint}; checkout {left}"
    )))
}

/// createWorktree after the add: the sparse checkout, then the carry; its warning, or the failure
/// that removes the worktree.
fn settle(p: &Planned) -> Option<Result<Option<String>, Failure>> {
    if !p.sparse.is_empty() {
        let mut args = vec!["sparse-checkout", "set", "--cone", "--"];
        args.extend(p.sparse.iter().map(String::as_str));
        let ran = match crate::git::command::command(&p.path, &args, 60) {
            Ok(ran) => ran,
            Err(failed) => return Some(Err(Failure::new(failed.code, failed.message))),
        };
        if !ran.ok {
            let detail = ran
                .detail()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Command failed: git -C {} {}", p.path, args.join(" ")));
            let message = format!("cannot set sparse checkout: {detail}");
            return Some(Err(Failure::new("usage", message)));
        }
    }
    crate::worktrees::create::carry::carry_entries(&p.repo, &p.path, &p.carry)
}

/// A worktree `createWorktree` would add, every check made.
pub struct Planned {
    pub repo: String,
    root: String,
    pub path: String,
    pub branch: String,
    base: Option<String>,
    /// The settings' base for a new branch, and the fetch stamps when its base is fetched first.
    default_base: Option<String>,
    fetch: Option<String>,
    /// The branch is there already, so no new one starts.
    local: bool,
    reused: bool,
    nested: bool,
    sparse: Vec<String>,
    carry: Vec<String>,
    pub setup: Vec<String>,
    /// Its settings' `setupWhile: parallel`.
    parallel: bool,
    /// Its setup left to a Setup session beside the agent (`setupBeside`), not run here.
    pub beside: bool,
    /// Its setup runs, or its Setup session opened, so a failed start keeps the worktree
    /// (launchWorktrees' `kept` and `keep`).
    pub keeps: std::cell::Cell<bool>,
    /// A patch it starts with, applied once its setup ran (mesa open --apply-diff), and whether that
    /// was refused.
    pub patch: Option<String>,
    pub patch_refused: std::cell::Cell<bool>,
}

impl Planned {
    /// createWorktree with `setupBeside`: a `setupWhile: parallel` setup is left to a Setup session.
    pub fn leave_setup(&mut self) {
        self.beside = self.parallel && !self.setup.is_empty();
    }

    /// `step` (patch::check, then patch::apply) of its patch, when it has one.
    fn patched(&self, step: fn(&str, &str) -> Result<(), String>) -> Result<(), Failure> {
        let Some(patch) = &self.patch else {
            return Ok(());
        };
        step(&self.path, patch).map_err(|why| {
            self.patch_refused.set(true);
            Failure::usage(format!("the share's diff does not apply here: {why}"))
        })
    }
}

/// `createWorktree`'s checks before git adds anything for a session's start: `Err` with core's
/// refusal, `None` for the original (a path there already, an unapproved setup, whose refusal
/// carries details a caller with only a code and message does not say; `planned` says them).
pub fn plan(
    call: &Call,
    config: &serde_json::Value,
    project: &str,
    branch: &str,
    base: Option<&str>,
) -> Option<Result<Planned, crate::sessions::start::launch::Refusal>> {
    match prepare(call, config, project, branch, base)? {
        Err(f) if f.details.is_some() => None,
        planned => Some(planned.map_err(|f| (f.code, f.message))),
    }
}

/// `plan` with core's refusal whole, an unapproved setup's details too.
pub fn planned(
    call: &Call,
    config: &serde_json::Value,
    project: &str,
    branch: &str,
    base: Option<&str>,
) -> Option<Result<Planned, Failure>> {
    prepare(call, config, project, branch, base)
}

fn words(v: &serde_json::Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w.as_str().map(str::to_owned))
        .collect()
}

/// `setupBesideFor`: whether a session's start on a new branch of the project at `repo` leaves
/// its setup to a Setup session (`setupWhile: parallel`); `None` for a mesa.yaml not read here.
pub fn beside(config: &serde_json::Value, repo: &str) -> Option<bool> {
    let own = crate::projects::registry::project_full(repo).ok()?;
    let at = own["worktrees"]
        .get("setupWhile")
        .unwrap_or(&config["worktrees"]["setupWhile"]);
    Some(at == "parallel")
}

/// `createWorktree`'s checks up to git's add, its sparse checkout, carry and approved setup kept
/// for after the add.
fn prepare(
    call: &Call,
    config: &serde_json::Value,
    project: &str,
    branch: &str,
    base: Option<&str>,
) -> Option<Result<Planned, Failure>> {
    let refuse = |code: &'static str, message: String| Some(Err(Failure::new(code, message)));
    let registry = crate::projects::registry::registry(Path::new(
        &crate::profile::context::path_of(call, "registry"),
    ))?;
    let Some(entry) = registry.iter().find(|e| e["name"] == project) else {
        return refuse(
            "not_found",
            format!("no project named {project}; see mesa projects"),
        );
    };
    // path.join and resolve normalise the registered path.
    let registered = entry["path"].as_str().unwrap_or_default();
    let repo = &absolute(registered).unwrap_or_else(|| registered.to_owned());
    let root = match root(call, config, repo, project)? {
        Ok(root) => root,
        Err(message) => return refuse("usage", message),
    };
    // A branch named . or .. is refused by check-ref-format below.
    let name = branch.replace('/', "-");
    let path = format!("{root}/{name}");
    // refuseHeld reads the session store first: the newest session holding a worktree there.
    if Path::new(&path).symlink_metadata().is_ok()
        && crate::sessions::record::lookups::has_records(call)?
    {
        let sessions = crate::profile::context::path_of(call, "sessions");
        let records: Vec<serde_json::Value> =
            match crate::sessions::record::store::listed(Path::new(&sessions)) {
                Ok(records) => records.into_iter().map(serde_json::Value::Object).collect(),
                Err(failure) => return Some(Err(failure)),
            };
        if let Some(id) = crate::sessions::record::holders::worktree_holders(&records).get(&path) {
            let holder = records.iter().find(|r| r["id"] == id.as_str())?;
            let held = crate::sessions::record::holders::held(holder)
                .into_iter()
                .find(|(_, w)| w["path"] == path.as_str())?;
            let message = format!(
                "session {id} has {}'s worktree at {path}: use that session, or pick another branch",
                held.1["branch"].as_str()?
            );
            return refuse("usage", message);
        }
    }
    if !Path::new(repo).join("mesa.yaml").exists() {
        let message =
            format!("no mesa.yaml in {repo}; add one or run mesa register {repo} --create");
        return refuse("not_found", message);
    }
    let own = match crate::projects::registry::project_full(repo) {
        Ok(own) => own,
        Err(failure) => return Some(Err(failure)),
    };
    let mut settings = config["worktrees"].clone();
    for (key, value) in own["worktrees"].as_object().into_iter().flatten() {
        settings[key] = value.clone();
    }
    let setup = match script(config, &own, entry, "setup") {
        Ok(setup) => setup,
        Err(failure) => return Some(Err(failure)),
    };
    let default_base = settings["base"].as_str();
    // requireGitTop.
    let top = match crate::git::command::command(repo, &["rev-parse", "--show-prefix"], 5) {
        Ok(ran) => ran,
        Err(_) => return None,
    };
    if !top.ok {
        let message = format!("{repo} is not a git repository: {}", top.detail()?);
        return refuse("usage", message);
    }
    if !top.stdout.trim().is_empty() {
        let message = format!(
            "{repo} is below the top folder of its git repository: --branch needs a project at the top"
        );
        return refuse("usage", message);
    }
    let ask = |args: &[&str]| -> Option<Option<String>> {
        Some(
            git(repo, args)?
                .ok()
                .map(|out| crate::shared::formats::schema::js_trim(&out).to_owned()),
        )
    };
    if ask(&["check-ref-format", "--branch", branch])?.as_deref() != Some(branch) {
        return refuse("usage", format!("{branch} is not a valid branch name"));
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
        return refuse("usage", message);
    }
    let fetch = if settings["fetch"] == true {
        Some(crate::profile::context::path_of(call, "fetches"))
    } else {
        None
    };
    Some(Ok(Planned {
        repo: repo.to_owned(),
        root,
        path,
        branch: branch.to_owned(),
        base: base.map(str::to_owned),
        default_base: default_base.map(str::to_owned),
        fetch,
        local: local.is_some(),
        reused,
        nested: config["worktrees"]["location"] == "nested",
        sparse: words(&settings["sparseDirectories"]),
        carry: words(&settings["carry"]),
        keeps: std::cell::Cell::new(!setup.is_empty()),
        patch: None,
        patch_refused: std::cell::Cell::new(false),
        parallel: settings["setupWhile"] == "parallel",
        beside: false,
        setup,
    }))
}

/// The commit-ish a new worktree of `project` starts at and the repository it is in, before any fetch.
pub(crate) fn start_of(
    call: &Call,
    config: &serde_json::Value,
    project: &str,
) -> Result<(String, String), Failure> {
    let branch = "session/from-a-share";
    let none = || Failure::usage(format!("{project} has no default branch to start from"));
    let planned = prepare(call, config, project, branch, None).ok_or_else(none)??;
    let base = match planned.default_base {
        Some(base) => Some(base),
        None => default_start(&planned.repo, branch).flatten(),
    };
    Ok((planned.repo, base.ok_or_else(none)?))
}

/// addWorktree from its fetch on (a branch only on origin, the base, then the base fetched), under
/// the path's lock, then `ignoreNestedWorktrees`, the sparse checkout and the carry: the worktree
/// `{path, branch, base?}` and its warning (a fetch that failed, a carry that stopped), or core's
/// refusal, what it added removed again.
pub fn make(p: &Planned) -> Option<Result<(serde_json::Value, Option<String>), Failure>> {
    let repo = p.repo.as_str();
    if let Some(stamps) = &p.fetch
        && !p.local
        && p.base.is_none()
        && p.default_base.is_none()
    {
        crate::worktrees::create::fetch::fetch_if_on_origin(repo, stamps, &p.branch)?;
    }
    let start = match (p.local, p.base.as_ref().or(p.default_base.as_ref())) {
        (true, _) => None,
        (false, Some(base)) => Some(base.clone()),
        (false, None) => match default_start(repo, &p.branch)? {
            Some(base) => Some(base),
            None => {
                let message = format!("{repo} has no default branch to start from: pass --base");
                return Some(Err(Failure::new("usage", message)));
            }
        },
    };
    let fetched = match (&p.fetch, &start) {
        (Some(stamps), Some(start)) => {
            crate::worktrees::create::fetch::fetch_base(repo, stamps, start)?
        }
        _ => None,
    };
    if let Err(e) = std::fs::create_dir_all(&p.root) {
        let message = crate::shared::state::node_error(&e, "mkdir", &p.root);
        return Some(Err(Failure::internal(message)));
    }
    let lock = format!("{}.lock", p.path);
    let added = crate::shared::state::locked_at(Path::new(&lock), || {
        add(repo, &p.root, &p.path, &p.branch, start.as_deref())
    });
    // withLock: the path's lock held by another mesa through its wait.
    let Some(added) = added else {
        let what = format!("the worktree {}", p.path);
        return Some(Err(crate::shared::state::locked_by(
            &what,
            Path::new(&lock),
            "worktree",
        )));
    };
    if let Err(message) = added? {
        return Some(Err(Failure::new("usage", message)));
    }
    let made = start.or(if p.reused { p.base.clone() } else { None });
    // ignoreNestedWorktrees: nested worktrees are machine-local.
    if p.nested {
        crate::git::exclude::exclude(repo, &[".mesa-worktrees".to_owned()])?;
    }
    // After git's add: a failed sparse checkout or carry removes the worktree again.
    let settled = settle(p)?.and_then(|stopped| p.patched(patch::check).map(|()| stopped));
    let stopped = match settled {
        Ok(stopped) => stopped,
        Err(failure) => {
            discard(p);
            return Some(Err(failure));
        }
    };
    let mut data = json!({"path": p.path, "branch": p.branch});
    if let Some(made) = made {
        data["base"] = json!(made);
    }
    Some(Ok((
        data,
        crate::sessions::start::launch::join_warnings(fetched, stopped),
    )))
}

/// `removeWorktree` of a worktree a failed start made: best effort, its new branch with it.
pub fn discard(p: &Planned) {
    let _ = git_within(&p.repo, &["worktree", "remove", "--force", &p.path]);
    let _ = std::fs::remove_dir_all(&p.path);
    if !p.local || p.reused {
        let _ = git_within(&p.repo, &["branch", "-D", &p.branch]);
    }
}

/// location.ts `worktreeRoot`: the folder a project's worktrees go in, or the refusal of a custom
/// root inside the project.
fn root(
    call: &Call,
    config: &serde_json::Value,
    repo: &str,
    project: &str,
) -> Option<Result<String, String>> {
    let profile_root = crate::profile::context::path_of(call, "root");
    let profile = Path::new(&profile_root).file_name()?.to_str()?;
    let parent = Path::new(repo).parent()?.to_str()?.trim_end_matches('/');
    Some(Ok(match config["worktrees"]["location"].as_str()? {
        "profile" => format!(
            "{}/{project}",
            crate::profile::context::path_of(call, "worktrees")
        ),
        "sibling" => format!("{parent}/.mesa-worktrees/{profile}/{project}"),
        "nested" => format!("{repo}/.mesa-worktrees/{profile}"),
        "custom" => {
            let custom = config["worktrees"]["customRoot"].as_str()?;
            let inside = relative(&absolute(repo)?, &absolute(custom)?);
            if inside.is_empty() || !inside.starts_with("..") {
                let message =
                    "custom worktree root must be outside the project; use nested location";
                return Some(Err(message.to_owned()));
            }
            absolute(&format!("{custom}/{profile}/{project}"))?
        }
        _ => return None,
    }))
}

/// posix `path.relative` of two normalised absolute paths.
pub(crate) fn relative(from: &str, to: &str) -> String {
    let parts = |p: &str| {
        p.split('/')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (from, to) = (parts(from), parts(to));
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut out = vec!["..".to_owned(); from.len() - common];
    out.extend(to[common..].iter().cloned());
    out.join("/")
}

/// `defaultBase`: the branch on origin, else origin's default, else the branch the checkout is on.
fn default_start(repo: &str, branch: &str) -> Option<Option<String>> {
    let on_origin = format!("refs/remotes/origin/{branch}");
    if said(repo, &["show-ref", "--verify", &on_origin])
        .ok()?
        .is_some()
    {
        return Some(Some(format!("origin/{branch}")));
    }
    if let Some(base) = origin_default(repo).ok()? {
        return Some(Some(base));
    }
    said(repo, &["symbolic-ref", "--short", "-q", "HEAD"]).ok()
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
        let ran = crate::shared::process::run("git", &args, seconds)?;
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
    crate::git::command::git_within(repo, args, 60)
}

/// worktrees/create.ts `checkoutWorktree` (mesa open --checkout): `selected`, an existing linked
/// worktree of `project` that no unfinished session uses, on its branch, or on a new one Mesa
/// names when it is detached (its head the base); core's refusal otherwise.
pub fn checkout(
    call: &Call,
    project: &str,
    selected: &str,
) -> Option<Result<serde_json::Value, (&'static str, String)>> {
    let registry = crate::projects::registry::registry(Path::new(
        &crate::profile::context::path_of(call, "registry"),
    ))?;
    let path = match crate::git::command::resolve_checkout(&registry, project, Some(selected)) {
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
    let sessions = crate::profile::context::path_of(call, "sessions");
    let records: Vec<serde_json::Value> =
        crate::sessions::record::store::readable(Path::new(&sessions))?
            .into_iter()
            .map(serde_json::Value::Object)
            .collect();
    let running =
        crate::sessions::record::holders::checkout_holders(&records, project, &root, &path);
    if !running.is_empty() {
        let ids: Vec<&str> = running.iter().filter_map(|r| r["id"].as_str()).collect();
        let message = format!(
            "session {} runs in {path}: use it, or stop it first",
            ids.join(", ")
        );
        return Some(Err(("usage", message)));
    }
    // Git may list a worktree by a linked path; the checkout is its real one.
    let listed = match crate::worktrees::list::listing(&root) {
        Ok(listed) => listed,
        Err(failed) => return Some(Err((failed.code, failed.message))),
    };
    let linked = listed
        .into_iter()
        .find(|w| std::fs::canonicalize(&w.path).is_ok_and(|p| p.to_str() == Some(path.as_str())));
    if let Some(branch) = linked.as_ref().and_then(|w| w.branch.clone()) {
        return Some(Ok(json!({"path": path, "branch": branch})));
    }
    let branch = crate::sessions::start::open::session_branch_name()?;
    let made = match crate::git::command::command(&path, &["switch", "--quiet", "-c", &branch], 5) {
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
